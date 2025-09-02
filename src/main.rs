use axum::{
    extract::{DefaultBodyLimit, Multipart},
    http::StatusCode,
    response::Json,
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};

use tower_http::{
    cors::{Any, CorsLayer},
    limit::RequestBodyLimitLayer,
};
use tracing::{error, info, warn};

const MAX_FILE_SIZE: usize = 2 * 1024 * 1024; // 2MB

#[derive(Serialize, Deserialize)]
struct QRDecodeResponse {
    success: bool,
    data: Option<String>,
    error: Option<String>,
    filename: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct HealthResponse {
    status: String,
    message: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Khởi tạo tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "qrdecode_server=debug,tower_http=debug".into()),
        )
        .init();

    info!("Khởi động QR Decode Server...");

    // Tạo router
    let app = Router::new()
        .route("/", get(health_check))
        .route("/health", get(health_check))
        .route("/decode", post(decode_qr_code))
        .layer(CorsLayer::new().allow_origin(Any).allow_headers(Any))
        .layer(DefaultBodyLimit::disable())
        .layer(RequestBodyLimitLayer::new(MAX_FILE_SIZE));

    // Bind server
    info!("Attempting to bind to 0.0.0.0:3000...");
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    info!("Successfully bound to 0.0.0.0:3000");
    info!("Server đang chạy trên http://0.0.0.0:3000");
    
    info!("Starting axum serve...");
    axum::serve(listener, app).await?;
    
    info!("Server stopped");
    Ok(())
}

async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        message: "QR Decode Server đang hoạt động bình thường".to_string(),
    })
}

async fn decode_qr_code(mut multipart: Multipart) -> Result<Json<QRDecodeResponse>, StatusCode> {
    while let Some(field) = multipart.next_field().await.map_err(|_| StatusCode::BAD_REQUEST)? {
        let name = field.name().unwrap_or("").to_string();
        
        if name == "file" || name == "image" {
            let filename = field.file_name().map(|s| s.to_string());
            let content_type = field.content_type().unwrap_or("").to_string();
            
            // Kiểm tra content type
            if !content_type.starts_with("image/") {
                warn!("File không phải là image: {}", content_type);
                return Ok(Json(QRDecodeResponse {
                    success: false,
                    data: None,
                    error: Some("File phải là định dạng image".to_string()),
                    filename,
                }));
            }
            
            // Đọc dữ liệu file
            let data = field.bytes().await.map_err(|_| StatusCode::BAD_REQUEST)?;
            
            // Kiểm tra kích thước file
            if data.len() > MAX_FILE_SIZE {
                warn!("File quá lớn: {} bytes", data.len());
                return Ok(Json(QRDecodeResponse {
                    success: false,
                    data: None,
                    error: Some(format!("File quá lớn. Tối đa {} MB", MAX_FILE_SIZE / 1024 / 1024)),
                    filename,
                }));
            }
            
            info!("Đang xử lý file: {:?}, kích thước: {} bytes", filename, data.len());
            
            // Decode QR code
            match decode_qr_from_bytes(&data).await {
                Ok(qr_data) => {
                    info!("Decode thành công QR code");
                    return Ok(Json(QRDecodeResponse {
                        success: true,
                        data: Some(qr_data),
                        error: None,
                        filename,
                    }));
                }
                Err(err) => {
                    error!("Lỗi decode QR code: {}", err);
                    return Ok(Json(QRDecodeResponse {
                        success: false,
                        data: None,
                        error: Some(format!("Không thể decode QR code: {}", err)),
                        filename,
                    }));
                }
            }
        }
    }
    
    // Không tìm thấy file field
    Ok(Json(QRDecodeResponse {
        success: false,
        data: None,
        error: Some("Không tìm thấy file trong request".to_string()),
        filename: None,
    }))
}

async fn decode_qr_from_bytes(image_data: &[u8]) -> anyhow::Result<String> {
    // Chuyển về background task để không block async runtime
    let image_data = image_data.to_vec();
    
    tokio::task::spawn_blocking(move || -> anyhow::Result<String> {
        use image::{ImageBuffer, Luma, imageops};
        
        // Load image
        let img = image::load_from_memory(&image_data)?;
        info!("Original image dimensions: {}x{}", img.width(), img.height());
        
        // Try multiple preprocessing approaches
        let approaches = vec![
            ("original", img.clone()),
            ("resized_large", img.resize(1024, 1024, image::imageops::FilterType::Lanczos3)),
            ("resized_small", img.resize(512, 512, image::imageops::FilterType::Lanczos3)),
        ];
        
        for (approach_name, processed_img) in approaches {
            info!("Trying approach: {} ({}x{})", approach_name, processed_img.width(), processed_img.height());
            
            match try_decode_with_preprocessing(&processed_img, approach_name) {
                Ok(content) => {
                    info!("Successfully decoded with approach: {}", approach_name);
                    return Ok(content);
                }
                Err(e) => {
                    info!("Failed with approach {}: {}", approach_name, e);
                    continue;
                }
            }
        }
        
        anyhow::bail!("Không thể decode QR code với tất cả các phương pháp preprocessing")
    }).await?
}

fn try_decode_with_preprocessing(img: &image::DynamicImage, approach: &str) -> anyhow::Result<String> {
    use image::imageops;
    
    // Convert to grayscale
    let mut luma_img = img.to_luma8();
    let (width, height) = luma_img.dimensions();
    
    // Apply different preprocessing based on approach
    match approach {
        "original" => {
            // No additional processing
        }
        "resized_large" | "resized_small" => {
            // Enhance contrast for resized images
            enhance_contrast(&mut luma_img);
        }
        _ => {}
    }
    
    // Try with original orientation
    if let Ok(content) = decode_with_rqrr(&luma_img) {
        return Ok(content);
    }
    
    // Try with rotation variants
    for rotation in [90, 180, 270] {
        info!("Trying rotation: {}°", rotation);
        let rotated = match rotation {
            90 => imageops::rotate90(&luma_img),
            180 => imageops::rotate180(&luma_img),
            270 => imageops::rotate270(&luma_img),
            _ => continue,
        };
        
        if let Ok(content) = decode_with_rqrr(&rotated) {
            info!("Successfully decoded with {}° rotation", rotation);
            return Ok(content);
        }
    }
    
    anyhow::bail!("Không thể decode với approach: {}", approach)
}

fn enhance_contrast(img: &mut image::ImageBuffer<image::Luma<u8>, Vec<u8>>) {
    // Simple contrast enhancement
    for pixel in img.pixels_mut() {
        let value = pixel[0];
        // Increase contrast: if > 128 make whiter, if < 128 make darker
        pixel[0] = if value > 128 {
            std::cmp::min(255, (value as f32 * 1.2) as u8)
        } else {
            std::cmp::max(0, (value as f32 * 0.8) as u8)
        };
    }
}

fn decode_with_rqrr(luma_img: &image::ImageBuffer<image::Luma<u8>, Vec<u8>>) -> anyhow::Result<String> {
    let (width, height) = luma_img.dimensions();
    let raw_data = luma_img.as_raw();
    
    // Tạo rqrr::PreparedImage từ raw bytes với dimensions
    let mut prepared_img = rqrr::PreparedImage::prepare_from_greyscale(
        width as usize,
        height as usize,
        |x, y| raw_data[y * width as usize + x],
    );
    
    // Detect QR codes
    let grids = prepared_img.detect_grids();
    
    if grids.is_empty() {
        anyhow::bail!("Không tìm thấy QR code");
    }
    
    info!("Found {} QR grid(s)", grids.len());
    
    // Try to decode each detected grid
    for (i, grid) in grids.iter().enumerate() {
        match grid.decode() {
            Ok((meta, content)) => {
                info!("Successfully decoded grid {} with metadata: {:?}", i, meta);
                return Ok(content);
            }
            Err(e) => {
                info!("Failed to decode grid {}: {:?}", i, e);
                continue;
            }
        }
    }
    
    anyhow::bail!("Không thể decode bất kỳ QR grid nào")
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_health_check() {
        let response = health_check().await;
        assert_eq!(response.0.status, "ok");
    }
}
