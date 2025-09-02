# Multi-stage build để giảm kích thước image
FROM rust:1.81-slim-bullseye AS builder

# Cài đặt dependencies hệ thống cần thiết
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Tạo working directory
WORKDIR /app

# Copy Cargo files trước để cache dependencies
COPY Cargo.toml ./
# Tạo Cargo.lock nếu chưa có (Docker sẽ tạo khi build dependencies)
RUN touch Cargo.lock

# Tạo dummy src để build dependencies
RUN mkdir src && \
    echo "fn main() {}" > src/main.rs && \
    cargo build --release && \
    rm -rf src

# Copy source code thật
COPY src ./src

# Build application với optimization cho resource hạn chế
RUN cargo build --release

# Runtime stage - sử dụng debian slim để giảm kích thước
FROM debian:bullseye-slim

# Cài đặt runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl1.1 \
    wget \
    && rm -rf /var/lib/apt/lists/* \
    && adduser --disabled-password --gecos '' appuser

# Copy binary từ builder stage
COPY --from=builder /app/target/release/qrdecode-server /usr/local/bin/qrdecode-server

# Chuyển sang user không phải root
USER appuser

# Set environment variables cho production
ENV RUST_LOG=info
ENV RUST_BACKTRACE=1

# Expose port
EXPOSE 3000

# Health check - sử dụng wget thay vì curl
HEALTHCHECK --interval=30s --timeout=10s --start-period=15s --retries=3 \
    CMD wget --no-verbose --tries=1 --spider http://localhost:3000/health || exit 1

# Cài đặt resource limits trong container
# Giới hạn memory và CPU sẽ được set trong docker-compose
CMD ["qrdecode-server"]
