//! Arrow-key picker. Two-column table on stderr: icon basename on the left,
//! source vendor on the right (color-coded). Selected row is reverse-video.
//! ↑/↓ (or k/j) navigate with wrap-around, Enter selects, q/Esc cancels.

use anyhow::Result;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind},
    execute, queue,
    style::{Attribute, Color, Print, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{self, Clear, ClearType},
};
use std::io::{stderr, Write};

pub struct Row {
    pub name: String,
    pub vendor: String,
}

/// Show the picker; return the chosen index or `None` if the user cancels.
pub fn pick(items: &[Row]) -> Result<Option<usize>> {
    if items.is_empty() {
        return Ok(None);
    }
    let n = items.len();
    let mut sel: usize = 0;
    let mut drawn = false;

    // Layout: leave room for the "> " prefix (2), two-space gutter (2),
    // and the longest vendor label so the right column aligns.
    let (term_w, _) = terminal::size().unwrap_or((80, 24));
    let vendor_w = items.iter().map(|r| r.vendor.chars().count()).max().unwrap_or(0);
    let raw_name_w = items.iter().map(|r| r.name.chars().count()).max().unwrap_or(0);
    let max_name_w = (term_w as usize).saturating_sub(2 + 2 + vendor_w + 1).max(8);
    let name_w = raw_name_w.min(max_name_w);

    let mut err = stderr();
    writeln!(err, "{} matches  ↑/↓ navigate  Enter copy  q cancel", n)?;
    err.flush()?;

    terminal::enable_raw_mode()?;

    let result = (|| -> Result<Option<usize>> {
        loop {
            if drawn {
                for _ in 0..n {
                    queue!(err, cursor::MoveToPreviousLine(1), Clear(ClearType::CurrentLine))?;
                }
            }
            for (i, row) in items.iter().enumerate() {
                let name_disp = truncate(&row.name, name_w);
                if i == sel {
                    // Whole row in reverse video — vendor color would clash with
                    // reverse-on-white, so we drop it for the selected row.
                    queue!(
                        err,
                        SetAttribute(Attribute::Reverse),
                        Print(format!(
                            "> {name:<width$}  {vendor}",
                            name = name_disp,
                            width = name_w,
                            vendor = row.vendor,
                        )),
                        SetAttribute(Attribute::Reset),
                        Print("\r\n"),
                    )?;
                } else {
                    queue!(
                        err,
                        Print(format!("  {name:<width$}  ", name = name_disp, width = name_w)),
                        SetForegroundColor(vendor_color(&row.vendor)),
                        Print(&row.vendor),
                        ResetColor,
                        Print("\r\n"),
                    )?;
                }
            }
            err.flush()?;
            drawn = true;

            match event::read()? {
                Event::Key(ev) if ev.kind == KeyEventKind::Press => match ev.code {
                    KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('K') => {
                        sel = if sel == 0 { n - 1 } else { sel - 1 };
                    }
                    KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('J') => {
                        sel = (sel + 1) % n;
                    }
                    KeyCode::Enter => {
                        clear_picker(&mut err, n)?;
                        return Ok(Some(sel));
                    }
                    KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => {
                        clear_picker(&mut err, n)?;
                        return Ok(None);
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    })();

    terminal::disable_raw_mode()?;
    result
}

fn vendor_color(vendor: &str) -> Color {
    match vendor {
        "aws" => Color::Yellow,
        "azure" => Color::Blue,
        "gcp" => Color::Red,
        "cncf" => Color::Magenta,
        "k8s" => Color::Cyan,
        _ => Color::Reset,
    }
}

/// Char-aware truncation that pads with an ellipsis when over budget.
fn truncate(s: &str, max: usize) -> String {
    let count = s.chars().count();
    if count <= max {
        s.to_string()
    } else {
        let kept: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{kept}…")
    }
}

fn clear_picker<W: Write>(err: &mut W, n: usize) -> Result<()> {
    for _ in 0..n {
        queue!(err, cursor::MoveToPreviousLine(1), Clear(ClearType::CurrentLine))?;
    }
    execute!(err, cursor::MoveToPreviousLine(1), Clear(ClearType::CurrentLine))?;
    Ok(())
}
