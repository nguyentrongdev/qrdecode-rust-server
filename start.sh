#!/bin/bash

# Quick start script cho QR Decode Server

set -e

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

echo -e "${BLUE}"
echo "╔══════════════════════════════════════╗"
echo "║         QR Decode Server             ║"
echo "║      Quick Start Script              ║"
echo "╚══════════════════════════════════════╝"
echo -e "${NC}"

# Kiểm tra Docker
if ! command -v docker &> /dev/null; then
    echo -e "${RED}❌ Docker không được cài đặt!${NC}"
    echo "Vui lòng cài đặt Docker trước khi tiếp tục."
    exit 1
fi

# Kiểm tra Docker Compose
if ! command -v docker compose &> /dev/null; then
    echo -e "${RED}❌ Docker Compose không được cài đặt!${NC}"
    echo "Vui lòng cài đặt Docker Compose trước khi tiếp tục."
    exit 1
fi

echo -e "${GREEN}✅ Docker và Docker Compose đã sẵn sàng${NC}"
echo ""

# Dừng services cũ nếu có
echo -e "${YELLOW}🛑 Dừng services cũ (nếu có)...${NC}"
docker compose down 2>/dev/null || true

# Build và start services
echo -e "${YELLOW}🔨 Building và starting services...${NC}"
docker compose up --build -d

# Chờ services khởi động
echo -e "${YELLOW}⏳ Đợi services khởi động...${NC}"
sleep 20

# Kiểm tra health
echo -e "${YELLOW}🔍 Kiểm tra health của services...${NC}"
echo ""

# Test health endpoint  
if command -v curl &> /dev/null; then
    if curl -s http://localhost:4000/health > /dev/null; then
        HEALTH_OK=true
    else
        HEALTH_OK=false
    fi
elif command -v wget &> /dev/null; then
    if wget --quiet --spider http://localhost:4000/health; then
        HEALTH_OK=true
    else
        HEALTH_OK=false
    fi
else
    echo -e "${YELLOW}⚠️  Không tìm thấy curl hoặc wget, bỏ qua health check...${NC}"
    HEALTH_OK=true
fi

if [ "$HEALTH_OK" = true ]; then
    echo -e "${GREEN}✅ Server đang hoạt động tốt!${NC}"
    echo ""
    
    # Show service info
    echo -e "${BLUE}📊 Thông tin services:${NC}"
    docker compose ps
    echo ""
    
    echo -e "${BLUE}📋 Endpoints có sẵn:${NC}"
    echo "  🌐 Health Check: http://localhost:4000/health"
    echo "  📱 QR Decode:    http://localhost:4000/decode"
    echo ""
    
    echo -e "${BLUE}🔧 Useful commands:${NC}"
    echo "  📊 View logs:      make logs"
    echo "  📈 View stats:     make stats"
    echo "  🧪 Test API:       ./test_api.sh"
    echo "  🛑 Stop services:  make stop"
    echo ""
    
    echo -e "${GREEN}🎉 QR Decode Server đã sẵn sàng sử dụng!${NC}"
    
else
    echo -e "${RED}❌ Server không phản hồi!${NC}"
    echo ""
    echo -e "${YELLOW}🔍 Kiểm tra status containers:${NC}"
    docker compose ps
    echo ""
    echo -e "${YELLOW}📋 Kiểm tra logs để debug:${NC}"
    echo "  docker compose logs qrdecode-server"
    echo "  docker compose logs nginx"
    echo ""
    echo -e "${YELLOW}💡 Thử chạy lại với:${NC}"
    echo "  docker compose down && ./start.sh"
    exit 1
fi
