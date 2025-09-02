# Makefile cho QR Decode Server

.PHONY: help build run stop clean logs test dev

# Default target
help:
	@echo "QR Decode Server - Available commands:"
	@echo ""
	@echo "  build     - Build Docker images"
	@echo "  run       - Start services với Docker Compose"
	@echo "  dev       - Start services trong development mode"
	@echo "  stop      - Stop tất cả services"
	@echo "  clean     - Clean up containers và images"
	@echo "  logs      - Xem logs của tất cả services"
	@echo "  logs-rust - Xem logs của Rust server"
	@echo "  logs-nginx- Xem logs của Nginx"
	@echo "  test      - Chạy tests"
	@echo "  test-qr   - Tạo QR code test images"
	@echo "  health    - Kiểm tra health của services"
	@echo "  stats     - Xem resource usage"
	@echo "  setup     - Build và start services (one command)"

# Build Docker images
build:
	docker compose build

# Start services
run:
	docker compose up -d

# Development mode với auto-rebuild
dev:
	docker compose up --build

# Stop services
stop:
	docker compose down

# Clean up everything
clean:
	docker compose down -v
	docker system prune -f
	docker image prune -f

# View logs
logs:
	docker compose logs -f

# View Rust server logs only
logs-rust:
	docker compose logs -f qrdecode-server

# View Nginx logs only  
logs-nginx:
	docker compose logs -f nginx

# Run tests
test:
	cargo test

# Health check
health:
	@echo "Checking health..."
	@curl -s http://localhost/health | jq . || echo "Service not responding"

# Show resource stats
stats:
	docker stats --no-stream

# Create test QR codes
test-qr:
	python3 create_test_qr.py

# Quick setup - build và run
setup: build run
	@echo "Services started. Checking health in 10 seconds..."
	@sleep 10
	@make health
