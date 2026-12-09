//! Generates the prototype pixel art into `assets/`. Hand-replace the PNGs later
//! without touching code, as long as the sheet layouts stay the same.
//!
//! Run with: `cargo run --example gen_art`
//!
//! Outputs:
//! - `assets/tiles/grass.png`      64x16: four 16x16 grass tiles (plain + 3 variants)
//! - `assets/tiles/interior.png`   64x16: four 16x16 room tiles (floor A, floor B, wall top, wall base)
//! - `assets/sprites/house.png`    64x64: a house on the 4x4 tile grid (door area left dark)
//! - `assets/sprites/door.png`     64x24: 4 frames of 16x24 (closed -> open toward the left hinge)
//! - `assets/sprites/mat.png`      24x8:  doormat
//! - `assets/sprites/foundation.png` 64x16: stone slab matching the house's solid bottom row
//! - `assets/sprites/fence.png`    16x8:  half-height fence segment (tiles side by side)
//! - `assets/sprites/player.png`   48x64: 3 cols (idle, walk A, walk B) x 4 rows (down, up, left, right)

use std::fs;
use std::path::Path;

use image::{Rgba, RgbaImage, imageops};

const OUTLINE: u32 = 0x1e1520;

// Grass
const GRASS_BASE: u32 = 0x6bbd4a;
const GRASS_DARK: u32 = 0x58a23b;
const GRASS_LIGHT: u32 = 0x80cf5c;
const GRASS_DEEP: u32 = 0x3f7d2c;
const FLOWER_WHITE: u32 = 0xf7f7f0;
const FLOWER_YELLOW: u32 = 0xf3d23c;
const FLOWER_PINK: u32 = 0xf08cb4;

// House
const WALL: u32 = 0xd9b27c;
const WALL_DARK: u32 = 0xb8925a;
const FOUNDATION: u32 = 0x8a7a68;
const ROOF_A: u32 = 0xa8392f;
const ROOF_B: u32 = 0x8c2e26;
const BRICK: u32 = 0x7a4a3a;
const DOORWAY: u32 = 0x2a1d14;
const DOOR: u32 = 0x6b4226;
const DOOR_DARK: u32 = 0x4e2f1a;
const KNOB: u32 = 0xf2d26b;
const GLASS: u32 = 0x9fd3ff;
const FRAME: u32 = 0x5a3b1e;

// Interior
const FLOOR: u32 = 0xb07a45;
const FLOOR_SEAM: u32 = 0x7d5230;
const STONE: u32 = 0x5b4a3e;
const STONE_DARK: u32 = 0x3a2e26;
const BASEBOARD: u32 = 0x8a6a4a;

// Mat
const MAT: u32 = 0x9c3b3b;
const MAT_LIGHT: u32 = 0xc05a5a;

// Foundation
const SLAB: u32 = 0x8f8478;
const SLAB_DARK: u32 = 0x6e645a;
const MORTAR: u32 = 0x5a5249;

// Fence
const WOOD: u32 = 0xa56c3a;
const WOOD_DARK: u32 = 0x6b4628;

// Player
const HAIR: u32 = 0x5b3a1e;
const SKIN: u32 = 0xf0c08f;
const EYE: u32 = 0x1a1a1a;
const SHIRT: u32 = 0x3d7fd6;
const SHIRT_DARK: u32 = 0x2b5ca8;
const PANTS: u32 = 0x34405e;
const SHOE: u32 = 0x2a1a12;

fn rgb(hex: u32) -> Rgba<u8> {
    Rgba([(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255])
}

/// Cheap deterministic hash so the speckle is stable between runs.
fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = x.wrapping_mul(0x27d4_eb2d) ^ y.wrapping_mul(0x1656_67b1) ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h
}

fn put(img: &mut RgbaImage, x: i32, y: i32, hex: u32) {
    if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
        img.put_pixel(x as u32, y as u32, rgb(hex));
    }
}

fn rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, hex: u32) {
    for dy in 0..h {
        for dx in 0..w {
            put(img, x + dx, y + dy, hex);
        }
    }
}

/// Paints a 1px outline on every opaque pixel that touches a transparent pixel or the image edge.
fn outline(img: &mut RgbaImage, hex: u32) {
    let src = img.clone();
    let (w, h) = (src.width() as i32, src.height() as i32);
    for y in 0..h {
        for x in 0..w {
            if src.get_pixel(x as u32, y as u32)[3] == 0 {
                continue;
            }
            let touches_empty = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| {
                let (nx, ny) = (x + dx, y + dy);
                nx < 0 || ny < 0 || nx >= w || ny >= h || src.get_pixel(nx as u32, ny as u32)[3] == 0
            });
            if touches_empty {
                img.put_pixel(x as u32, y as u32, rgb(hex));
            }
        }
    }
}

fn grass_tile(variant: u32) -> RgbaImage {
    let mut img = RgbaImage::new(16, 16);
    for y in 0..16u32 {
        for x in 0..16u32 {
            let roll = hash(x, y, variant) % 100;
            let hex = if roll < 10 {
                GRASS_DARK
            } else if roll > 92 {
                GRASS_LIGHT
            } else {
                GRASS_BASE
            };
            put(&mut img, x as i32, y as i32, hex);
        }
    }

    match variant {
        // Tufts: little darker "v" shapes.
        1 => {
            for (tx, ty) in [(3, 5), (10, 10), (6, 13)] {
                put(&mut img, tx - 1, ty, GRASS_DEEP);
                put(&mut img, tx, ty - 1, GRASS_DEEP);
                put(&mut img, tx + 1, ty, GRASS_DEEP);
            }
        }
        // White flowers.
        2 => flower(&mut img, 4, 4, FLOWER_WHITE),
        // Mixed yellow and pink flowers.
        3 => {
            flower(&mut img, 11, 3, FLOWER_YELLOW);
            flower(&mut img, 5, 11, FLOWER_PINK);
        }
        _ => {}
    }
    img
}

fn flower(img: &mut RgbaImage, x: i32, y: i32, petal: u32) {
    put(img, x, y - 1, petal);
    put(img, x - 1, y, petal);
    put(img, x + 1, y, petal);
    put(img, x, y + 1, petal);
    put(img, x, y, FLOWER_YELLOW);
}

/// Room tiles: two floor variants with offset plank joints, a wall top, and a wall base with a baseboard line.
fn interior_sheet() -> RgbaImage {
    let mut sheet = RgbaImage::new(64, 16);
    for (index, variant) in [0u32, 1].into_iter().enumerate() {
        let ox = index as i32 * 16;
        let mut tile = RgbaImage::new(16, 16);
        rect(&mut tile, 0, 0, 16, 16, FLOOR);
        // Plank seams every 8 rows, joints offset per variant so neighbouring tiles don't repeat visibly.
        for seam in [7, 15] {
            rect(&mut tile, 0, seam, 16, 1, FLOOR_SEAM);
        }
        let joint_x = if variant == 0 { 0 } else { 4 };
        rect(&mut tile, joint_x, 0, 1, 7, FLOOR_SEAM);
        rect(&mut tile, joint_x + 8, 8, 1, 7, FLOOR_SEAM);
        // A little grain so the floor isn't flat.
        for y in 0..16u32 {
            for x in 0..16u32 {
                if hash(x, y, 40 + variant).is_multiple_of(23) {
                    put(&mut tile, x as i32, y as i32, FLOOR_SEAM);
                }
            }
        }
        imageops::overlay(&mut sheet, &tile, ox as i64, 0);
    }

    // Wall top: stone blocks.
    let mut wall_top = RgbaImage::new(16, 16);
    rect(&mut wall_top, 0, 0, 16, 16, STONE);
    for y in [5, 11] {
        rect(&mut wall_top, 0, y, 16, 1, STONE_DARK);
    }
    rect(&mut wall_top, 7, 0, 1, 5, STONE_DARK);
    rect(&mut wall_top, 3, 6, 1, 5, STONE_DARK);
    rect(&mut wall_top, 11, 6, 1, 5, STONE_DARK);
    imageops::overlay(&mut sheet, &wall_top, 32, 0);

    // Wall base: darker stone with a baseboard along the top edge.
    let mut wall_base = RgbaImage::new(16, 16);
    rect(&mut wall_base, 0, 0, 16, 16, STONE_DARK);
    rect(&mut wall_base, 0, 0, 16, 3, BASEBOARD);
    rect(&mut wall_base, 0, 3, 16, 1, STONE_DARK);
    imageops::overlay(&mut sheet, &wall_base, 48, 0);

    sheet
}

/// 64x64 house on the 4x4 tile grid. Roof fills the top 32 rows, walls the bottom 32.
/// The bottom-centre 16x24 area is left dark: the animated door sprite sits on top of it.
fn house() -> RgbaImage {
    let mut img = RgbaImage::new(64, 64);

    // Walls with horizontal plank lines and a stone foundation strip.
    rect(&mut img, 0, 32, 64, 32, WALL);
    for y in (34..58).step_by(4) {
        rect(&mut img, 0, y, 64, 1, WALL_DARK);
    }
    rect(&mut img, 0, 58, 64, 6, FOUNDATION);

    // Doorway (dark) in the bottom-centre, 16 px wide and 24 px tall.
    rect(&mut img, 24, 40, 16, 24, DOORWAY);

    // Two windows in the upper wall, with cross frames.
    for wx in [8, 44] {
        rect(&mut img, wx, 36, 12, 10, GLASS);
        rect(&mut img, wx + 5, 36, 2, 10, FRAME);
        rect(&mut img, wx, 40, 12, 2, FRAME);
    }

    // Chimney sits behind the roof so it appears to emerge from it.
    rect(&mut img, 44, 3, 6, 14, BRICK);

    // Roof: rows widen toward the eaves, which span the full 64 px. Shingle bands alternate.
    for y in 0..32 {
        let half = 6 + (y * 26) / 31;
        let color = if (y / 4) % 2 == 0 { ROOF_A } else { ROOF_B };
        rect(&mut img, 32 - half, y, half * 2, 1, color);
    }

    outline(&mut img, OUTLINE);
    img
}

/// 4 frames of 16x24 side by side. Frame 0 is closed; later frames narrow the door toward the
/// left hinge, revealing the dark doorway behind it.
fn door_sheet() -> RgbaImage {
    let mut sheet = RgbaImage::new(64, 24);
    for (frame, width) in [16, 12, 8, 3].into_iter().enumerate() {
        let ox = frame as i32 * 16;
        rect(&mut sheet, ox, 0, 16, 24, DOORWAY);
        rect(&mut sheet, ox, 0, width, 24, DOOR);
        // Plank lines.
        for y in [6, 12, 18] {
            rect(&mut sheet, ox, y, width, 1, DOOR_DARK);
        }
        // Frame edge on the open side.
        if width > 0 {
            rect(&mut sheet, ox + width - 1, 0, 1, 24, DOOR_DARK);
        }
        if frame == 0 {
            put(&mut sheet, ox + 12, 12, KNOB);
        }
    }
    sheet
}

/// 24x8 doormat with a woven stripe.
fn mat() -> RgbaImage {
    let mut img = RgbaImage::new(24, 8);
    rect(&mut img, 0, 0, 24, 8, MAT);
    for x in (0..24).step_by(4) {
        rect(&mut img, x, 2, 2, 4, MAT_LIGHT);
    }
    outline(&mut img, OUTLINE);
    img
}

/// 64x16 stone slab: two rows of blocks with staggered joints, darker hatching, outline.
fn foundation() -> RgbaImage {
    let mut img = RgbaImage::new(64, 16);
    rect(&mut img, 0, 0, 64, 16, SLAB);
    // Horizontal mortar line between the two block rows.
    rect(&mut img, 0, 7, 64, 1, MORTAR);
    // Vertical joints, staggered between the rows.
    for x in [15, 31, 47, 63] {
        rect(&mut img, x, 0, 1, 7, MORTAR);
    }
    for x in [7, 23, 39, 55] {
        rect(&mut img, x, 8, 1, 8, MORTAR);
    }
    // Diagonal hatching so the slab reads as solid stone.
    for y in 0..16 {
        for x in 0..64 {
            if (x + y) % 9 == 0 {
                put(&mut img, x, y, SLAB_DARK);
            }
        }
    }
    outline(&mut img, OUTLINE);
    img
}

/// 16x8 fence segment: two rails and two posts, one at each end so neighbouring tiles join.
/// No outline, so joins between segments stay seamless.
fn fence() -> RgbaImage {
    let mut img = RgbaImage::new(16, 8);
    rect(&mut img, 0, 2, 16, 1, WOOD);
    rect(&mut img, 0, 5, 16, 1, WOOD);
    rect(&mut img, 1, 0, 2, 8, WOOD);
    rect(&mut img, 13, 0, 2, 8, WOOD);
    // Shadowed bottom edge.
    rect(&mut img, 0, 7, 16, 1, WOOD_DARK);
    rect(&mut img, 1, 1, 1, 6, WOOD_DARK);
    rect(&mut img, 13, 1, 1, 6, WOOD_DARK);
    img
}

#[derive(Clone, Copy)]
enum Facing {
    Down,
    Up,
    Left,
}

/// Draws one 16x16 frame. `step` 0 = idle, 1 = left foot forward, 2 = right foot forward.
/// Right-facing frames are produced by mirroring the left-facing ones.
fn player_frame(facing: Facing, step: u32) -> RgbaImage {
    let mut img = RgbaImage::new(16, 16);
    match facing {
        Facing::Down | Facing::Up => {
            // Head: hair on top, face (or back of head) below.
            rect(&mut img, 4, 0, 8, 3, HAIR);
            if matches!(facing, Facing::Down) {
                rect(&mut img, 4, 3, 8, 4, SKIN);
                put(&mut img, 6, 4, EYE);
                put(&mut img, 9, 4, EYE);
            } else {
                rect(&mut img, 4, 3, 8, 4, HAIR);
            }
            // Body and arms.
            rect(&mut img, 4, 7, 8, 5, SHIRT);
            rect(&mut img, 2, 7, 2, 5, SHIRT_DARK);
            rect(&mut img, 12, 7, 2, 5, SHIRT_DARK);
            rect(&mut img, 2, 11, 2, 1, SKIN);
            rect(&mut img, 12, 11, 2, 1, SKIN);
            // Legs: a raised leg is drawn 1px higher.
            leg_front(&mut img, 4, step == 1);
            leg_front(&mut img, 9, step == 2);
        }
        Facing::Left => {
            // Side head: hair at the back (right), face on the left.
            rect(&mut img, 4, 0, 8, 3, HAIR);
            rect(&mut img, 9, 3, 3, 4, HAIR);
            rect(&mut img, 4, 3, 5, 4, SKIN);
            put(&mut img, 5, 4, EYE);
            // Body and forward arm.
            rect(&mut img, 5, 7, 6, 5, SHIRT);
            rect(&mut img, 6, 8, 2, 4, SHIRT_DARK);
            rect(&mut img, 6, 11, 2, 1, SKIN);
            // Front leg (x 6) and back leg (x 9).
            leg_side(&mut img, 6, step == 1);
            leg_side(&mut img, 9, step == 2);
        }
    }
    outline(&mut img, OUTLINE);
    img
}

/// Front/back view leg: pants plus shoe, shortened by one row when raised.
fn leg_front(img: &mut RgbaImage, x: i32, raised: bool) {
    if raised {
        rect(img, x, 12, 3, 2, PANTS);
        rect(img, x, 14, 3, 1, SHOE);
    } else {
        rect(img, x, 12, 3, 3, PANTS);
        rect(img, x, 15, 3, 1, SHOE);
    }
}

/// Side view leg, 2px wide.
fn leg_side(img: &mut RgbaImage, x: i32, raised: bool) {
    if raised {
        rect(img, x - 1, 12, 2, 2, PANTS);
        rect(img, x - 1, 14, 2, 1, SHOE);
    } else {
        rect(img, x, 12, 2, 3, PANTS);
        rect(img, x, 15, 2, 1, SHOE);
    }
}

fn save(img: &RgbaImage, path: &Path) {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).expect("create asset directory");
    }
    img.save(path).expect("write png");
    println!("wrote {} ({}x{})", path.display(), img.width(), img.height());
}

fn main() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");

    // Grass sheet: four tiles side by side.
    let mut grass = RgbaImage::new(64, 16);
    for variant in 0..4 {
        imageops::overlay(&mut grass, &grass_tile(variant), (variant * 16) as i64, 0);
    }
    save(&grass, &assets.join("tiles/grass.png"));

    save(&interior_sheet(), &assets.join("tiles/interior.png"));
    save(&house(), &assets.join("sprites/house.png"));
    save(&door_sheet(), &assets.join("sprites/door.png"));
    save(&mat(), &assets.join("sprites/mat.png"));
    save(&foundation(), &assets.join("sprites/foundation.png"));
    save(&fence(), &assets.join("sprites/fence.png"));

    // Player sheet: rows = down, up, left, right; cols = idle, walk A, walk B.
    let mut player = RgbaImage::new(48, 64);
    let rows = [Facing::Down, Facing::Up, Facing::Left];
    for (row, facing) in rows.into_iter().enumerate() {
        for step in 0..3 {
            let frame = player_frame(facing, step);
            imageops::overlay(&mut player, &frame, (step * 16) as i64, (row * 16) as i64);
            if matches!(facing, Facing::Left) {
                let mirrored = imageops::flip_horizontal(&frame);
                imageops::overlay(&mut player, &mirrored, (step * 16) as i64, 48);
            }
        }
    }
    // Rows 0-2 are written above; row 3 (right) is the mirrored left row.
    save(&player, &assets.join("sprites/player.png"));
}
