use crate::auth::models::User;
use crate::goals::models::Goal;
use crate::goals::{self, progress};
use crate::household::models::{Invite, Member, MemberView};
use crate::household::schemas::{MemberInput, MemberPatch};
use crate::infra::models::{PREFIX_MEMBER, new_id};
use crate::infra::schemas::AppError;
use sqlx::{PgConnection, PgPool};

pub async fn list_members(
    db: &PgPool,
    workspace_id: &str,
    goals: &[Goal],
) -> Result<Vec<Member>, AppError> {
    let mut members: Vec<Member> = sqlx::query_as(
        "SELECT id, name, user_id, income, expenses, income - expenses AS surplus
         FROM members WHERE workspace_id = $1 ORDER BY id",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?;
    let puts = progress::member_puts(goals);
    for member in &mut members {
        member.put = puts.get(&member.id).copied().unwrap_or(0);
    }
    Ok(members)
}

pub async fn member_views(
    db: &PgPool,
    workspace_id: &str,
    viewer_id: &str,
) -> Result<Vec<MemberView>, AppError> {
    let goals = goals::services::list(db, workspace_id).await?;
    let members = list_members(db, workspace_id, &goals).await?;
    Ok(members
        .into_iter()
        .map(|member| MemberView {
            linked: member.user_id.is_some(),
            is_you: member.user_id.as_deref() == Some(viewer_id),
            member,
        })
        .collect())
}

async fn find_member(
    db: &PgPool,
    workspace_id: &str,
    viewer_id: &str,
    id: &str,
) -> Result<MemberView, AppError> {
    member_views(db, workspace_id, viewer_id)
        .await?
        .into_iter()
        .find(|view| view.member.id == id)
        .ok_or(AppError::NotFound)
}

pub async fn create_member(
    db: &PgPool,
    workspace_id: &str,
    viewer_id: &str,
    input: MemberInput,
) -> Result<MemberView, AppError> {
    let id = new_id(PREFIX_MEMBER);
    sqlx::query(
        "INSERT INTO members (id, workspace_id, name, income, expenses) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(&id)
    .bind(workspace_id)
    .bind(input.name)
    .bind(input.income)
    .bind(input.expenses)
    .execute(db)
    .await?;
    find_member(db, workspace_id, viewer_id, &id).await
}

pub async fn update_member(
    db: &PgPool,
    workspace_id: &str,
    viewer_id: &str,
    id: &str,
    input: MemberPatch,
) -> Result<MemberView, AppError> {
    sqlx::query(
        "UPDATE members SET name = COALESCE($3, name), income = COALESCE($4, income),
         expenses = COALESCE($5, expenses) WHERE id = $1 AND workspace_id = $2",
    )
    .bind(id)
    .bind(workspace_id)
    .bind(input.name)
    .bind(input.income)
    .bind(input.expenses)
    .execute(db)
    .await?;
    find_member(db, workspace_id, viewer_id, id).await
}

async fn owner_of(tx: &mut PgConnection, workspace_id: &str) -> Result<String, AppError> {
    Ok(
        sqlx::query_scalar("SELECT owner_id FROM workspaces WHERE id = $1")
            .bind(workspace_id)
            .fetch_one(tx)
            .await?,
    )
}

async fn linked_user(
    tx: &mut PgConnection,
    workspace_id: &str,
    id: &str,
) -> Result<Option<String>, AppError> {
    sqlx::query_scalar("SELECT user_id FROM members WHERE id = $1 AND workspace_id = $2")
        .bind(id)
        .bind(workspace_id)
        .fetch_optional(tx)
        .await?
        .ok_or(AppError::NotFound)
}

pub async fn delete_member(
    db: &PgPool,
    workspace_id: &str,
    requester_id: &str,
    id: &str,
) -> Result<(), AppError> {
    let mut tx = db.begin().await?;
    let seat = match linked_user(&mut tx, workspace_id, id).await? {
        Some(target) => {
            let owner = owner_of(&mut tx, workspace_id).await?;
            if target == owner {
                return Err(AppError::Conflict(
                    "the owner cannot be removed".to_string(),
                ));
            }
            if target == requester_id {
                return Err(AppError::Conflict(
                    "leave the household instead".to_string(),
                ));
            }
            if requester_id != owner {
                return Err(AppError::Forbidden(
                    "only the owner can remove another user".to_string(),
                ));
            }
            Some((lock_seat(&mut tx, &target).await?, target))
        }
        None => None,
    };
    sqlx::query("SELECT 1 FROM members WHERE id = $1 AND workspace_id = $2 FOR UPDATE")
        .bind(id)
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    if let Some((seat, target)) = seat
        && seat.current == workspace_id
    {
        move_seat(&mut tx, &target, &seat, &seat.own).await?;
    }
    sqlx::query(
        "DELETE FROM goal_splits WHERE workspace_id = $2 AND goal_id IN
         (SELECT goal_id FROM goal_splits WHERE member_id = $1 AND workspace_id = $2)",
    )
    .bind(id)
    .bind(workspace_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM members WHERE id = $1 AND workspace_id = $2")
        .bind(id)
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn invite(db: &PgPool, workspace_id: &str, user_id: &str) -> Result<Invite, AppError> {
    sqlx::query_as(
        "INSERT INTO invite_codes (workspace_id, code)
         SELECT id, replace(gen_random_uuid()::text, '-', '')
         FROM workspaces WHERE id = $1 AND owner_id = $2
         ON CONFLICT (workspace_id) DO UPDATE SET code = invite_codes.code
         RETURNING code",
    )
    .bind(workspace_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::Forbidden("only the owner can invite".to_string()))
}

struct Seat {
    current: String,
    own: String,
}

async fn lock_seat(tx: &mut PgConnection, user_id: &str) -> Result<Seat, AppError> {
    let (current, own) = sqlx::query_as(
        "SELECT m.workspace_id, w.id FROM memberships m
         JOIN workspaces w ON w.owner_id = m.user_id AND w.scope = m.scope
         WHERE m.user_id = $1 AND m.scope = 'household' FOR UPDATE OF m",
    )
    .bind(user_id)
    .fetch_one(tx)
    .await?;
    Ok(Seat { current, own })
}

async fn move_seat(
    tx: &mut PgConnection,
    user_id: &str,
    seat: &Seat,
    target: &str,
) -> Result<(), AppError> {
    if seat.current != seat.own {
        sqlx::query("UPDATE members SET user_id = NULL WHERE workspace_id = $1 AND user_id = $2")
            .bind(&seat.current)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM invite_codes WHERE workspace_id = $1")
            .bind(&seat.current)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "UPDATE memberships SET workspace_id = $2 WHERE user_id = $1 AND scope = 'household'",
    )
    .bind(user_id)
    .bind(target)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

pub async fn join(db: &PgPool, user: &User, code: &str) -> Result<(), AppError> {
    let mut tx = db.begin().await?;
    let seat = lock_seat(&mut tx, &user.id).await?;
    sqlx::query(
        "SELECT 1 FROM invite_codes WHERE code = $1 OR workspace_id = $2
         ORDER BY workspace_id FOR UPDATE",
    )
    .bind(code)
    .bind(&seat.current)
    .execute(&mut *tx)
    .await?;
    let target: String =
        sqlx::query_scalar("SELECT workspace_id FROM invite_codes WHERE code = $1")
            .bind(code)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(AppError::NotFound)?;
    if target == seat.current {
        return Err(AppError::Conflict("already in this household".to_string()));
    }
    move_seat(&mut tx, &user.id, &seat, &target).await?;
    sqlx::query(
        "INSERT INTO members (id, workspace_id, user_id, name) VALUES ($1, $2, $3, $4)
         ON CONFLICT (workspace_id, user_id) DO NOTHING",
    )
    .bind(new_id(PREFIX_MEMBER))
    .bind(&target)
    .bind(&user.id)
    .bind(&user.name)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn leave(db: &PgPool, user_id: &str) -> Result<(), AppError> {
    let mut tx = db.begin().await?;
    let seat = lock_seat(&mut tx, user_id).await?;
    if seat.current == seat.own {
        return Err(AppError::Conflict(
            "already on your own household".to_string(),
        ));
    }
    move_seat(&mut tx, user_id, &seat, &seat.own).await?;
    tx.commit().await?;
    Ok(())
}
