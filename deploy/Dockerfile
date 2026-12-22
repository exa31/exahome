# Stage 1: Build React Frontend
FROM node:22-slim AS fe-builder
WORKDIR /app/frontend
COPY frontend/package*.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

# Stage 2: Build Rust single-binary server with embedded UI
FROM rust:1-slim-bookworm AS be-builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
COPY backend ./backend
COPY src-tauri/Cargo.toml ./src-tauri/Cargo.toml
COPY --from=fe-builder /app/frontend/dist ./frontend/dist
RUN mkdir -p src-tauri/src && echo "fn main() {}" > src-tauri/src/main.rs && \
    cargo build --release -p exahome-backend --features embed-ui

# Stage 3: Minimal runtime image
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=be-builder /app/target/release/exahome-server /usr/local/bin/exahome-server
RUN mkdir -p /data
EXPOSE 5050
VOLUME ["/data"]
CMD ["exahome-server", "serve", "--host", "0.0.0.0", "--port", "5050", "--data-dir", "/data"]
