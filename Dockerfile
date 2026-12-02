# Stage 1: Build React/Vite frontend
FROM node:20-alpine AS frontend-builder
WORKDIR /app/frontend
COPY frontend/package.json ./
RUN npm install
COPY frontend/ ./
RUN npm run build

# Stage 2: Build Rust Axum backend
FROM rust:slim AS backend-builder
WORKDIR /app/backend
COPY backend/Cargo.toml ./
# Cache dependencies
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --release && rm -rf src
COPY backend/src ./src
RUN touch src/main.rs && cargo build --release

# Stage 3: Self-hosted runtime with rustc + clippy + binary + static UI + curriculum
FROM rust:slim
RUN rustup component add clippy && useradd -m -u 10001 rustdojo
WORKDIR /app

COPY --from=backend-builder /app/backend/target/release/rustdojo /usr/local/bin/rustdojo
COPY --from=frontend-builder /app/frontend/dist /app/dist
COPY lessons /app/lessons

ENV PORT=3000
ENV STATIC_DIR=/app/dist
ENV CURRICULUM_PATH=/app/lessons/curriculum.json

USER rustdojo
EXPOSE 3000

CMD ["rustdojo"]
