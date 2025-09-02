use axum::{
    extract::{DefaultBodyLimit, Multipart},
    http::StatusCode,
    response::Json,
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use tokio::signal;
use tower_http::{
    cors::{Any, CorsLayer},
    limit::RequestBodyLimitLayer,
};
use tracing::{error, info, warn};
use std::time::Duration;
use image::GenericImageView;  // Add this for dimensions() method
use image::ImageBuffer;       // Add this for ImageBuffer type

const MAX_FILE_SIZE: usize = 10 * 1024 * 1024; // 10MB for better compatibility

#[derive(Serialize, Deserialize)]
struct QRDecodeResponse {
    success: bool,
    data: Option<String>,
    error: Option<String>,
    filename: Option<String>,
    processing_time_ms: Option<u128>,
}

#[derive(Serialize, Deserialize)]
struct HealthResponse {
    status: String,
    message: String,
    version: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing with better format
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "qrdecode_server=info,tower_http=info".into()),
        )
        .with_target(false)
        .with_thread_ids(true)
        .with_line_number(true)
        .init();

    info!("🚀 Starting QR Decode Server v1.0.0...");
    info!("📝 Log level: {}", std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_string()));
    
    // Create router with middleware
    let app = Router::new()
        .route("/", get(root_handler))
        .route("/health", get(health_check))
        .route("/decode", post(decode_qr_code))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_headers(Any)
                .allow_methods(Any)
        )
        .layer(DefaultBodyLimit::disable())
        .layer(RequestBodyLimitLayer::new(MAX_FILE_SIZE));

    // Bind to address with retry logic
    let addr = "0.0.0.0:3000";
    info!("📡 Attempting to bind to {}...", addr);
    
    let listener = match tokio::time::timeout(
        Duration::from_secs(5),
        tokio::net::TcpListener::bind(addr)
    ).await {
        Ok(Ok(listener)) => listener,
        Ok(Err(e)) => {
            error!("❌ Failed to bind to {}: {}", addr, e);
            return Err(anyhow::anyhow!("Cannot bind to address: {}", e));
        }
        Err(_) => {
            error!("❌ Timeout while binding to {}", addr);
            return Err(anyhow::anyhow!("Timeout binding to address"));
        }
    };
    
    info!("✅ Successfully bound to {}", addr);
    info!("🌐 Server is running on http://{}", addr);
    info!("📊 Max file size: {} MB", MAX_FILE_SIZE / 1024 / 1024);
    
    // Serve with graceful shutdown
    info!("🔄 Starting server with graceful shutdown support...");
    
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| anyhow::anyhow!("Server error: {}", e))?;
    
    info!("👋 Server stopped gracefully");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            info!("💔 Received Ctrl+C signal, shutting down...");
        },
        _ = terminate => {
            info!("💔 Received terminate signal, shutting down...");
        },
    }
}

async fn root_handler() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "service": "QR Decode Server",
        "version": "1.0.0",
        "endpoints": {
            "health": "/health",
            "decode": "/decode (POST)"
        }
    }))
}

async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "healthy".to_string(),
        message: "QR Decode Server is running".to_string(),
        version: "1.0.0".to_string(),
    })
}

async fn decode_qr_code(mut multipart: Multipart) -> Result<Json<QRDecodeResponse>, StatusCode> {
    let start_time = std::time::Instant::now();
    
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| {
            error!("Multipart error: {}", e);
            StatusCode::BAD_REQUEST
        })? 
    {
        let name = field.name().unwrap_or("").to_string();
        
        if name == "file" || name == "image" || name == "qr" {
            let filename = field.file_name().map(|s| s.to_string());
            let content_type = field.content_type().unwrap_or("").to_string();
            
            info!("📥 Received file: {:?}, content-type: {}", filename, content_type);
            
            // More flexible content type checking
            if !content_type.is_empty() && 
               !content_type.starts_with("image/") && 
               !content_type.contains("octet-stream") {
                warn!("⚠️ Unexpected content type: {}", content_type);
            }
            
            // Read file data
            let data = field.bytes().await.map_err(|e| {
                error!("Failed to read file data: {}", e);
                StatusCode::BAD_REQUEST
            })?;
            
            // Check file size
            if data.len() > MAX_FILE_SIZE {
                warn!("📦 File too large: {} bytes", data.len());
                return Ok(Json(QRDecodeResponse {
                    success: false,
                    data: None,
                    error: Some(format!("File too large. Maximum {} MB", MAX_FILE_SIZE / 1024 / 1024)),
                    filename,
                    processing_time_ms: Some(start_time.elapsed().as_millis()),
                }));
            }
            
            info!("🔍 Processing file: {:?}, size: {} bytes", filename, data.len());
            
            // Decode QR code
            match decode_qr_from_bytes(&data).await {
                Ok(qr_data) => {
                    let processing_time = start_time.elapsed().as_millis();
                    info!("✅ Successfully decoded QR code in {}ms", processing_time);
                    return Ok(Json(QRDecodeResponse {
                        success: true,
                        data: Some(qr_data),
                        error: None,
                        filename,
                        processing_time_ms: Some(processing_time),
                    }));
                }
                Err(err) => {
                    error!("❌ QR decode error: {}", err);
                    return Ok(Json(QRDecodeResponse {
                        success: false,
                        data: None,
                        error: Some(format!("Cannot decode QR: {}", err)),
                        filename,
                        processing_time_ms: Some(start_time.elapsed().as_millis()),
                    }));
                }
            }
        }
    }
    
    // No file field found
    warn!("⚠️ No file field found in request");
    Ok(Json(QRDecodeResponse {
        success: false,
        data: None,
        error: Some("No file found in request. Use 'file', 'image', or 'qr' as field name".to_string()),
        filename: None,
        processing_time_ms: Some(start_time.elapsed().as_millis()),
    }))
}

async fn decode_qr_from_bytes(image_data: &[u8]) -> anyhow::Result<String> {
    let image_data = image_data.to_vec();
    
    tokio::task::spawn_blocking(move || -> anyhow::Result<String> {
        use image::DynamicImage;
        
        // Load image with better error handling
        let img = image::load_from_memory(&image_data)
            .map_err(|e| anyhow::anyhow!("Invalid image format: {}", e))?;
        
        info!("📐 Image dimensions: {}x{}", img.width(), img.height());
        
        // Optimize processing based on image size
        let approaches = if img.width() > 2000 || img.height() > 2000 {
            vec![
                ("resized_large", resize_image(&img, 1920)),
                ("resized_medium", resize_image(&img, 1024)),
                ("resized_small", resize_image(&img, 640)),
            ]
        } else {
            vec![
                ("original", img.clone()),
                ("enhanced", enhance_image(&img)),
            ]
        };
        
        for (approach_name, processed_img) in approaches {
            info!("🔄 Trying approach: {} ({}x{})", 
                approach_name, processed_img.width(), processed_img.height());
            
            if let Ok(content) = try_decode_with_preprocessing(&processed_img, approach_name) {
                info!("🎯 Decoded with approach: {}", approach_name);
                return Ok(content);
            }
        }
        
        anyhow::bail!("Unable to decode QR code with any method")
    })
    .await
    .map_err(|e| anyhow::anyhow!("Task join error: {}", e))?
}

fn resize_image(img: &image::DynamicImage, max_size: u32) -> image::DynamicImage {
    let (width, height) = img.dimensions();
    if width > max_size || height > max_size {
        img.resize(max_size, max_size, image::imageops::FilterType::Lanczos3)
    } else {
        img.clone()
    }
}

fn enhance_image(img: &image::DynamicImage) -> image::DynamicImage {
    let mut result = img.clone();
    result = result.adjust_contrast(1.2);
    result = result.brighten(10);
    result
}

fn try_decode_with_preprocessing(
    img: &image::DynamicImage, 
    approach: &str
) -> anyhow::Result<String> {
    use image::imageops;
    
    let mut luma_img = img.to_luma8();
    
    // Additional enhancement for specific approaches
    if approach.contains("enhanced") || approach.contains("resized") {
        enhance_contrast(&mut luma_img);
    }
    
    // Try original orientation first
    if let Ok(content) = decode_with_rqrr(&luma_img) {
        return Ok(content);
    }
    
    // Try rotations if original fails
    for rotation in [90, 180, 270] {
        let rotated = match rotation {
            90 => imageops::rotate90(&luma_img),
            180 => imageops::rotate180(&luma_img),
            270 => imageops::rotate270(&luma_img),
            _ => continue,
        };
        
        if let Ok(content) = decode_with_rqrr(&rotated) {
            info!("🔄 Decoded with {}° rotation", rotation);
            return Ok(content);
        }
    }
    
    anyhow::bail!("Cannot decode with approach: {}", approach)
}

fn enhance_contrast(img: &mut image::ImageBuffer<image::Luma<u8>, Vec<u8>>) {
    use imageproc::contrast::adaptive_threshold;
    use image::GrayImage;
    
    // Apply adaptive thresholding for better QR detection
    let (width, height) = img.dimensions();
    if width > 0 && height > 0 {
        for pixel in img.pixels_mut() {
            let value = pixel[0];
            pixel[0] = if value > 128 {
                std::cmp::min(255, (value as f32 * 1.3) as u8)
            } else {
                std::cmp::max(0, (value as f32 * 0.7) as u8)
            };
        }
    }
}

fn decode_with_rqrr(
    luma_img: &image::ImageBuffer<image::Luma<u8>, Vec<u8>>
) -> anyhow::Result<String> {
    let (width, height) = luma_img.dimensions();
    
    if width == 0 || height == 0 {
        anyhow::bail!("Invalid image dimensions");
    }
    
    let raw_data = luma_img.as_raw();
    
    let mut prepared_img = rqrr::PreparedImage::prepare_from_greyscale(
        width as usize,
        height as usize,
        |x, y| {
            let idx = y * width as usize + x;
            if idx < raw_data.len() {
                raw_data[idx]
            } else {
                0
            }
        },
    );
    
    let grids = prepared_img.detect_grids();
    
    if grids.is_empty() {
        anyhow::bail!("No QR code found in image");
    }
    
    info!("📊 Found {} QR grid(s)", grids.len());
    
    for (i, grid) in grids.iter().enumerate() {
        match grid.decode() {
            Ok((meta, content)) => {
                info!("✅ Decoded grid {} - version: {:?}", i, meta.version);
                return Ok(content);
            }
            Err(e) => {
                warn!("⚠️ Failed to decode grid {}: {:?}", i, e);
            }
        }
    }
    
    anyhow::bail!("Cannot decode any QR grid")
}