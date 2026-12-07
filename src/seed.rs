use crate::auth::services::{create_user, hash_password};
use crate::infra::models::{
    PREFIX_CONTRIBUTION, PREFIX_ENTRY, PREFIX_GOAL, PREFIX_HOLDING, PREFIX_SNAPSHOT,
    current_month_index, month_from_index, new_id, today,
};
use crate::infra::schemas::AppError;
use crate::scopes::enums::Scope;
use chrono::Days;
use sqlx::{PgConnection, PgPool};

const DEMO_EMAIL: &str = "demo@sprout.local";
const DEMO_PASSWORD: &str = "sprout-demo";
const DEMO_NAME: &str = "Demo";

struct DemoScope {
    scope: Scope,
    net_worth: i64,
    income: i64,
    expenses: i64,
    goals: &'static [(&'static str, i64, i32, &'static [i64])],
    upcoming: &'static [(&'static str, i64, &'static str, u64)],
    holdings: &'static [(&'static str, i64, f64)],
}

const DEMO: [DemoScope; 3] = [
    DemoScope {
        scope: Scope::Personal,
        net_worth: 84320,
        income: 7200,
        expenses: 5460,
        goals: &[
            (
                "Reserva de emergência",
                30000,
                24,
                &[
                    1200, 2500, 4100, 5400, 7000, 8600, 10100, 11800, 13400, 14900, 16100, 17200,
                ],
            ),
            (
                "Viagem ao Japão",
                18000,
                14,
                &[900, 2100, 3200, 4500, 5600, 6900, 8100, 9300, 10400, 11400],
            ),
            (
                "Quitar o cartão",
                9400,
                10,
                &[800, 1750, 2600, 3500, 4500, 5500, 6500, 7600],
            ),
        ],
        upcoming: &[
            ("Parcela do cartão", 480, "debt", 3),
            ("Salário", 7200, "credit", 5),
            ("Aporte no Tesouro", 1000, "invest", 6),
            ("Internet", 129, "debt", 9),
            ("Devolução de um amigo", 350, "credit", 12),
        ],
        holdings: &[
            ("Tesouro Selic 2029", 22400, 11.2),
            ("CDB 110% CDI", 14800, 10.4),
            ("Fundo de índice global", 9300, -3.4),
        ],
    },
    DemoScope {
        scope: Scope::Household,
        net_worth: 268900,
        income: 11400,
        expenses: 9870,
        goals: &[
            (
                "Entrada do apartamento",
                120000,
                48,
                &[
                    2000, 5100, 8000, 11000, 13800, 16900, 19800, 22600, 25700, 28600, 31400,
                    34200, 36800,
                ],
            ),
            (
                "Viagem em família",
                24000,
                12,
                &[1600, 3300, 4800, 6500, 8200, 9800, 11900, 13800, 15600],
            ),
            (
                "Reserva para reparos",
                15000,
                12,
                &[900, 2300, 3600, 4800, 6200, 7600, 9300, 11000, 12700, 14400],
            ),
        ],
        upcoming: &[
            ("Aluguel", 3200, "debt", 2),
            ("Salários do casal", 11400, "credit", 5),
            ("Aporte para o apartamento", 2500, "invest", 6),
            ("Mensalidade escolar", 1850, "debt", 8),
            ("Contas da casa", 640, "debt", 10),
        ],
        holdings: &[
            ("Tesouro IPCA+ 2035", 96000, 10.9),
            ("CDB 110% CDI", 41500, 10.4),
            ("Fundo imobiliário", 18700, -2.1),
        ],
    },
    DemoScope {
        scope: Scope::Company,
        net_worth: 412500,
        income: 26000,
        expenses: 21300,
        goals: &[
            (
                "Capital de giro",
                80000,
                12,
                &[
                    4000, 10500, 16000, 22800, 29000, 36400, 42000, 48900, 53600, 58200,
                ],
            ),
            (
                "Quitar o equipamento",
                45000,
                20,
                &[
                    2300, 4600, 7000, 9200, 11600, 14000, 16200, 18500, 21000, 23800, 26600, 29000,
                    31200, 33500,
                ],
            ),
            (
                "Reforma da loja",
                35000,
                10,
                &[3200, 7000, 10100, 13400, 17000, 20500, 24100],
            ),
        ],
        upcoming: &[
            ("Folha de pagamento", 18500, "debt", 4),
            ("Fatura de cliente", 26000, "credit", 6),
            ("Fornecedor", 5200, "debt", 8),
            ("Impostos", 7400, "debt", 11),
            ("Parcela do equipamento", 2300, "debt", 14),
        ],
        holdings: &[
            ("Fundo de caixa", 120000, 10.2),
            ("Fundo de recebíveis", 64000, 12.1),
        ],
    },
];

pub async fn seed_demo(db: &PgPool) -> Result<(), AppError> {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE email = $1)")
        .bind(DEMO_EMAIL)
        .fetch_one(db)
        .await?;
    if exists {
        return Ok(());
    }

    let hash = hash_password(DEMO_PASSWORD.to_string()).await?;
    let mut tx = db.begin().await?;
    let user = create_user(&mut tx, DEMO_NAME, DEMO_EMAIL, &hash).await?;
    for demo in &DEMO {
        let workspace_id: String = sqlx::query_scalar(
            "UPDATE workspaces SET income = $3, expenses = $4
             WHERE owner_id = $1 AND scope = $2 RETURNING id",
        )
        .bind(&user.id)
        .bind(demo.scope.as_str())
        .bind(demo.income)
        .bind(demo.expenses)
        .fetch_one(&mut *tx)
        .await?;
        seed_workspace(&mut tx, &workspace_id, demo).await?;
    }
    sqlx::query(
        "UPDATE workspaces SET receivable_days = 45, payable_days = 15
         WHERE owner_id = $1 AND scope = $2",
    )
    .bind(&user.id)
    .bind(Scope::Company.as_str())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    tracing::info!("demo account seeded");
    Ok(())
}

async fn seed_workspace(
    tx: &mut PgConnection,
    workspace_id: &str,
    demo: &DemoScope,
) -> Result<(), AppError> {
    sqlx::query("UPDATE members SET income = $2, expenses = $3 WHERE workspace_id = $1")
        .bind(workspace_id)
        .bind(demo.income)
        .bind(demo.expenses)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO net_worth_snapshots (id, workspace_id, date, value) VALUES ($1, $2, $3, $4)",
    )
    .bind(new_id(PREFIX_SNAPSHOT))
    .bind(workspace_id)
    .bind(today())
    .bind(demo.net_worth)
    .execute(&mut *tx)
    .await?;

    for &(name, target, months, history) in demo.goals {
        let goal_id = new_id(PREFIX_GOAL);
        let start = current_month_index() - history.len() as i32;
        sqlx::query(
            "INSERT INTO goals (id, workspace_id, name, target, months, start_month)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(&goal_id)
        .bind(workspace_id)
        .bind(name)
        .bind(target)
        .bind(months)
        .bind(month_from_index(start))
        .execute(&mut *tx)
        .await?;
        let mut saved = 0;
        for (month, &total) in (start..).zip(history) {
            sqlx::query(
                "INSERT INTO goal_contributions (id, workspace_id, goal_id, month, amount)
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(new_id(PREFIX_CONTRIBUTION))
            .bind(workspace_id)
            .bind(&goal_id)
            .bind(month_from_index(month))
            .bind(total - saved)
            .execute(&mut *tx)
            .await?;
            saved = total;
        }
    }

    for &(name, amount, kind, in_days) in demo.upcoming {
        sqlx::query(
            "INSERT INTO entries (id, workspace_id, name, amount, kind, due_date)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(new_id(PREFIX_ENTRY))
        .bind(workspace_id)
        .bind(name)
        .bind(amount)
        .bind(kind)
        .bind(today() + Days::new(in_days))
        .execute(&mut *tx)
        .await?;
    }

    for &(name, value, change) in demo.holdings {
        sqlx::query(
            "INSERT INTO holdings (id, workspace_id, name, value, change)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(new_id(PREFIX_HOLDING))
        .bind(workspace_id)
        .bind(name)
        .bind(value)
        .bind(change)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}
