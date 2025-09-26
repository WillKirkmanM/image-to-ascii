use clap::{Parser, ValueEnum};
use image::{ImageReader, GenericImageView, Rgba};
use std::io::{self, Write};

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, ValueEnum, Debug)]
enum RenderMode {
    /// High-resolution mode using half-block characters (▀)
    Half,
    /// Lower-resolution mode using full-block characters (█)
    Full,
}

/// A tool to convert images to, true-color ASCII art in the terminal.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Path to the input image file
    #[arg(short, long)]
    path: String,

    /// Width of the output in characters
    #[arg(short, long, default_value_t = 100)]
    width: u32,

    /// The rendering mode to use for output
    #[arg(long, value_enum, default_value_t = RenderMode::Half)]
    mode: RenderMode,
}

fn main() {
    let args = Args::parse();

    // --- 1. Load the Image ---
    let img = match ImageReader::open(&args.path)
        .map_err(|e| e.to_string())
        .and_then(|reader| reader.decode().map_err(|e| e.to_string()))
    {
        Ok(img) => img,
        Err(e) => {
            eprintln!("Error loading image at '{}': {}", args.path, e);
            return;
        }
    };

    // --- 2. Calculate Correct Dimensions and Resize ---
    let (original_width, original_height) = img.dimensions();
    let aspect_ratio = original_height as f32 / original_width as f32;

    // Terminal characters are about twice as tall as they are wide.
    let new_height = match args.mode {
        // For half-block mode, we render 2 vertical pixels per character row.
        // This naturally compensates for the character aspect ratio, so we don't need to modify it.
        RenderMode::Half => (args.width as f32 * aspect_ratio) as u32,
        // For full-block mode, we render 1 vertical pixel per character row.
        // We must scale the height by ~0.5 to compensate for the character aspect ratio.
        RenderMode::Full => (args.width as f32 * aspect_ratio * 0.5) as u32,
    };
    
    // Ensure height is an even number for half-block mode to pair rows easily
    let new_height = if args.mode == RenderMode::Half && new_height % 2 != 0 {
        new_height + 1
    } else {
        new_height
    };
    
    let resized_img =
        img.resize_exact(args.width, new_height, image::imageops::FilterType::Lanczos3);

    // --- 3. Generate and Print ASCII Art ---
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    let mut buffer = String::new();

    match args.mode {
        RenderMode::Half => {
            // Iterate over the image rows in steps of 2
            for y in (0..new_height).step_by(2) {
                for x in 0..args.width {
                    let top_pixel = resized_img.get_pixel(x, y);
                    let bottom_pixel = if y + 1 < new_height {
                        resized_img.get_pixel(x, y + 1)
                    } else {
                        Rgba([0, 0, 0, 0]) // Transparent fallback
                    };
                    buffer.push_str(&get_half_block_char(&top_pixel, &bottom_pixel));
                }
                buffer.push_str("\x1B[0m\n"); // Reset color and add newline
            }
        }
        RenderMode::Full => {
            for y in 0..new_height {
                for x in 0..args.width {
                    let pixel = resized_img.get_pixel(x, y);
                    buffer.push_str(&get_full_block_char(&pixel));
                }
                buffer.push_str("\x1B[0m\n"); // Reset color and add newline
            }
        }
    }
    
    // Write the buffer to stdout and apply a final color reset
    write!(handle, "{}", buffer).unwrap();
    writeln!(handle, "\x1B[0m").unwrap();
}

/// Creates a colored half-block char '▀'. Top pixel is foreground, bottom is background.
fn get_half_block_char(top: &Rgba<u8>, bottom: &Rgba<u8>) -> String {
    // ANSI escape codes for 24-bit "true color"
    let top_color = format!("\x1B[38;2;{};{};{}m", top[0], top[1], top[2]);
    let bottom_color = format!("\x1B[48;2;{};{};{}m", bottom[0], bottom[1], bottom[2]);
    format!("{}{}\u{2580}", top_color, bottom_color) // U+2580 is the '▀' character
}

/// Creates a colored full-block char '█'. Pixel color is used for the foreground.
fn get_full_block_char(pixel: &Rgba<u8>) -> String {
    format!("\x1B[38;2;{};{};{}m\u{2588}", pixel[0], pixel[1], pixel[2]) // U+2588 is the '█' character
}