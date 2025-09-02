# QR Decode Server

A Rust server for decoding QR codes from images with Docker and Nginx, optimized for resource-constrained environments (1 core CPU, 1GB RAM, 10GB SSD).

## ✨ Features

- 🚀 **High Performance**: Written in Rust for maximum performance
- 📱 **QR Code Decoding**: Decode QR codes from multiple image formats (JPEG, PNG, WebP, etc.)
- 🛡️ **Security**: Rate limiting and validation to protect the server
- 📏 **Size Limit**: 2MB file upload limit
- 🐳 **Containerized**: Ready to deploy with Docker
- ⚡ **Nginx Proxy**: Load balancing and caching with Nginx
- 💾 **Resource Optimized**: Optimized for 1 core CPU and 1GB RAM

## 🏗️ Architecture

```
Client Request → Nginx (Port 4000) → Rust Server (Port 3000) → QR Decode
```

- **Nginx**: Reverse proxy, rate limiting, static file serving
- **Rust Server**: API endpoint for QR code decoding processing
- **Resource Limits**: 1 core CPU, 1GB RAM allocated efficiently

## 🚀 Installation and Setup

### System Requirements

- Docker and Docker Compose
- Minimum: 1 core CPU, 1GB RAM, 10GB disk space
- Recommended: 1.5GB RAM to ensure build process

### Clone and Build

```bash
# Clone repository
git clone <your-repo-url>
cd qrdecode-server

# Build and run with Docker Compose
docker compose up --build -d

# Check logs
docker compose logs -f

# Check status
docker compose ps
```

### Health Check

```bash
# Health check
curl http://localhost:4000/health

# Expected response:
# {"status":"ok","message":"QR Decode Server is running normally"}
```

### Create QR Code Test

```bash
# Create test QR code (requires Python + qrcode library)
pip install qrcode[pil]
python3 create_test_qr.py

# Or use online QR generator to create test image
```

## 📝 API Documentation

### Endpoints

#### 1. Health Check
```http
GET /health
```

**Response:**
```json
{
  "status": "ok",
  "message": "QR Decode Server is running normally"
}
```

#### 2. Decode QR Code
```http
POST /decode
Content-Type: multipart/form-data
```

**Parameters:**
- `file` or `image`: Image file containing QR code (max 2MB)

**Example with curl:**
```bash
curl -X POST \
  -F "file=@qrcode.png" \
  http://localhost:4000/decode
```

**Success Response:**
```json
{
  "success": true,
  "data": "QR code content",
  "error": null,
  "filename": "qrcode.png"
}
```

**Error Response:**
```json
{
  "success": false,
  "data": null,
  "error": "Could not decode QR code: <error details>",
  "filename": "qrcode.png"
}
```

## 🔧 Configuration

### Resource Limits

In `docker-compose.yml`:

```yaml
services:
  qrdecode-server:
    deploy:
      resources:
        limits:
          cpus: '0.7'     # 70% CPU for Rust server
          memory: 600M    # 600MB RAM
  
  nginx:
    deploy:
      resources:
        limits:
          cpus: '0.3'     # 30% CPU for Nginx
          memory: 400M    # 400MB RAM
```

### Nginx Rate Limiting

- API endpoints: 10 requests/second
- Upload endpoint: 2 requests/second
- Burst limits configured to handle traffic spikes

### Environment Variables

```bash
# Log level for Rust app
RUST_LOG=info

# Enable backtrace for debugging
RUST_BACKTRACE=1
```

## 📊 Monitoring

### Docker Stats
```bash
# View resource usage
docker stats qrdecode-server qrdecode-nginx

# View logs
docker compose logs --tail=100 -f qrdecode-server
docker compose logs --tail=100 -f nginx
```

### Health Checks

- Rust server: `http://localhost:3000/health`
- Nginx proxy: `http://localhost:4000/health`
- Automatic health checks every 30 seconds

## 🛠️ Development

### Build Local

```bash
# Build Rust binary
cargo build --release

# Run with cargo
RUST_LOG=debug cargo run

# Test
cargo test
```

### Docker Build Only

```bash
# Build image
docker build -t qrdecode-server .

# Run container
docker run -p 3000:3000 qrdecode-server
```

## 🔍 Troubleshooting

### Common Issues

1. **Out of Memory**
   ```bash
   # Check memory usage
   docker stats --no-stream
   
   # Increase swap if needed
   sudo swapon --show
   ```

2. **QR Code Not Detected**
   - Ensure image has sufficient resolution
   - QR code must be clear and not distorted
   - Try different image formats

3. **Rate Limiting**
   ```bash
   # Check nginx logs
   docker compose logs nginx | grep "limiting"
   ```

4. **Build Fails**
   ```bash
   # Clear Docker cache
   docker system prune -a
   
   # Rebuild without cache
   docker compose build --no-cache
   ```

### Performance Tuning

- **Reduce CPU usage**: Decrease `worker_processes` in nginx.conf
- **Reduce RAM usage**: Reduce buffer sizes in nginx.conf
- **Faster builds**: Use `cargo chef` for multi-stage builds

## 📈 Production Deployment

### Security Considerations

1. **Reverse Proxy**: Always run behind Nginx/reverse proxy
2. **HTTPS**: Configure SSL/TLS certificates
3. **Firewall**: Only expose ports 4000/443 (or 80 in production)
4. **Rate Limiting**: Already configured

### Scaling Options

- **Horizontal scaling**: Increase number of Rust server containers
- **Load balancing**: Configure upstream in Nginx
- **Resource limits**: Adjust according to available resources

## 📄 License

MIT License - see LICENSE file for more details.

## 🤝 Contributing

1. Fork the repository
2. Create feature branch
3. Commit changes
4. Push to branch
5. Create Pull Request

## 📞 Support

If you encounter issues, please create an issue in this repository with:
- OS and version
- Docker version
- Error logs
- Steps to reproduce
