use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Color,
};

pub fn set_cell(
    buf: &mut Buffer,
    area: Rect,
    x: i32,
    y: i32,
    ch: char,
    fg: Color,
    bg: Color,
) {
    if x >= 0 && y >= 0 && (x as u16) < area.width && (y as u16) < area.height {
        let cell = &mut buf[(x as u16, y as u16)];
        cell.set_char(ch).set_fg(fg).set_bg(bg);
    }
}

pub fn draw_fg(buf: &mut Buffer, area: Rect, x: i32, y: i32, ch: char, fg: Color) {
    if x >= 0 && y >= 0 && (x as u16) < area.width && (y as u16) < area.height {
        let cell = &mut buf[(x as u16, y as u16)];
        cell.set_char(ch).set_fg(fg);
    }
}
