use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridCell {
    pub index: u8,
    pub label_mn: &'static str,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub center_x: i32,
    pub center_y: i32,
}

const LABELS_MN: [&str; 9] = [
    "1 · Дээд зүүн",
    "2 · Дээд дунд",
    "3 · Дээд баруун",
    "4 · Дунд зүүн",
    "5 · Төв",
    "6 · Дунд баруун",
    "7 · Доод зүүн",
    "8 · Доод дунд",
    "9 · Доод баруун",
];

/// Compute 3x3 voice-navigable grid cells for a given screen resolution.
pub fn compute_grid(screen_width: i32, screen_height: i32) -> [GridCell; 9] {
    let w = (screen_width.max(300)) / 3;
    let h = (screen_height.max(300)) / 3;

    let mut cells = [GridCell {
        index: 1,
        label_mn: LABELS_MN[0],
        x: 0,
        y: 0,
        width: w,
        height: h,
        center_x: w / 2,
        center_y: h / 2,
    }; 9];

    for i in 0..9 {
        let row = (i / 3) as i32;
        let col = (i % 3) as i32;
        let x = col * w;
        let y = row * h;
        cells[i] = GridCell {
            index: (i + 1) as u8,
            label_mn: LABELS_MN[i],
            x,
            y,
            width: w,
            height: h,
            center_x: x + w / 2,
            center_y: y + h / 2,
        };
    }
    cells
}

/// Look up the exact center pixel coordinate of cell 1..=9.
pub fn cell_center(screen_width: i32, screen_height: i32, cell: u8) -> Option<(i32, i32)> {
    if !(1..=9).contains(&cell) {
        return None;
    }
    let grid = compute_grid(screen_width, screen_height);
    let target = grid[(cell - 1) as usize];
    Some((target.center_x, target.center_y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_center_of_cell_5() {
        assert_eq!(cell_center(1920, 1080, 5), Some((960, 540)));
        assert_eq!(cell_center(1920, 1080, 1), Some((320, 180)));
        assert_eq!(cell_center(1920, 1080, 10), None);
    }
}
