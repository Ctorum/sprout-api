FROM rust:1-alpine AS builder
RUN apk add --no-cache build-base
WORKDIR /app
COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY migrations migrations
RUN cargo build --release --locked

FROM alpine:3
RUN adduser -D -u 1000 appuser
COPY --from=builder /app/target/release/sprout-api /usr/local/bin/sprout-api
USER appuser
EXPOSE 8080
CMD ["sprout-api"]
