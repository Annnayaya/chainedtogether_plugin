use crate::{
    game::Game,
    vision::{Frame, Line, Reader},
};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

type Outcome<T> = Result<T, &'static str>;

#[derive(Debug, Default)]
struct Menu {
    visible: bool,
    target: Option<(i32, i32)>,
}

// A tooltip also mentions the highest point. Match the whole label and require
// another entry in the same column. Never infer a click from the row number.
fn locate(lines: &[Line], w: i32, h: i32) -> Menu {
    let mut menu = Menu::default();
    let mut labels = Vec::new();
    for line in lines {
        match line.text.as_str() {
            "最高解锁点" | "highestunlockedpoint" => labels.push(line),
            "传送"
            | "teleport"
            | "最近的安全位置"
            | "nearestsafelocation"
            | "加载检查点"
            | "loadcheckpoint" => menu.visible = true,
            _ => {}
        }
    }
    if let [label] = labels.as_slice() {
        let x = label.x + label.w / 2;
        let y = label.y + label.h / 2;
        let in_area = (w / 8..w * 3 / 5).contains(&x)
            && (h / 4..h / 2).contains(&y)
            && (h / 70..=h / 14).contains(&label.h)
            && (label.h * 2..=label.h * 14).contains(&label.w);
        let neighbor = lines.iter().any(|n| {
            let gap = label.y - n.y;
            let aligned = (label.x - n.x).abs() < h / 30;
            match n.text.as_str() {
                "最近的安全位置" | "nearestsafelocation" => {
                    aligned && (h / 25..h / 9).contains(&gap)
                }
                "加载检查点" | "loadcheckpoint" => aligned && (h / 25..h / 9).contains(&-gap),
                "传送" | "teleport" => {
                    (0..h / 6).contains(&(label.x - n.x)) && (h / 9..h / 4).contains(&gap)
                }
                _ => false,
            }
        });
        if in_area && neighbor {
            menu.target = Some((x, y));
        }
    }
    menu
}

fn scan(game: Game, reader: &Reader, enhance: bool) -> Outcome<Menu> {
    let mut frame = Frame::capture(game).ok_or("无法读取游戏画面，窗口可能已切换")?;
    if enhance {
        frame.enhance();
    }
    let lines = reader.read(&frame).map_err(|_| "Windows 文字识别失败")?;
    Ok(locate(&lines, game.w, game.h))
}

fn wait(game: Game, ms: u64) -> Outcome<()> {
    for _ in 0..ms.div_ceil(15) {
        sleep(Duration::from_millis(15));
        if !game.focused() {
            return Err("游戏窗口已变化，操作取消");
        }
    }
    Ok(())
}

pub fn go(game: Game, reader: &Reader) -> Outcome<()> {
    let start = Instant::now();
    let mut menu = scan(game, reader, false)?;
    if !menu.visible {
        game.pause()?;
        wait(game, 180)?;
    }
    let mut attempt = 0;
    while menu.target.is_none() && start.elapsed() < Duration::from_millis(1800) {
        if attempt > 0 {
            wait(game, 90)?;
        }
        menu = scan(game, reader, attempt % 2 == 1)?;
        if attempt == 1 && menu.visible && menu.target.is_none() {
            // Move off any tooltip covering the text. This position is never clicked.
            game.aim(game.w * 3 / 4, game.h / 2)?;
        }
        attempt += 1;
    }
    let (x, y) = menu
        .target
        .ok_or("未找到最高解锁点，请检查新手模式和菜单语言")?;
    game.aim(x, y)?;
    wait(game, 60)?;
    // Re-check on a fresh frame. A scroll, focus switch or a closed menu must
    // not turn the old position into a click on another action.
    let verified = scan(game, reader, false)?.target;
    let tolerance = game.h / 80;
    if !verified.is_some_and(|(a, b)| (a - x).abs() <= tolerance && (b - y).abs() <= tolerance)
        || start.elapsed() > Duration::from_secs(3)
    {
        return Err("菜单已变化或无法复核，未点击");
    }
    game.click(x, y)?;
    wait(game, 450)?;
    if scan(game, reader, false)?.target.is_some() {
        return Err("菜单仍在，请确认当前模式允许传送");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(text: &str, y: i32) -> Line {
        Line {
            text: text.to_owned(),
            x: 499,
            y,
            w: 185,
            h: 40,
        }
    }
    #[test]
    fn observed_chinese_menu() {
        let lines = [
            row("最近的安全位置", 310),
            row("最高解锁点", 390),
            row("加载检查点", 468),
        ];
        assert_eq!(locate(&lines, 1920, 1080).target, Some((591, 410)));
    }
    #[test]
    fn supports_scaled_menu() {
        let mut lines = [
            row("nearestsafelocation", 310),
            row("highestunlockedpoint", 390),
        ];
        for a in &mut lines {
            a.x *= 2;
            a.y *= 2;
            a.w *= 3;
            a.h *= 2;
        }
        assert_eq!(locate(&lines, 3840, 2160).target, Some((1275, 820)));
    }
    #[test]
    fn rejects_tooltips_missing_or_duplicate_buttons() {
        let mut lines = vec![
            row("最近的安全位置", 310),
            row("加载检查点", 468),
            row("传送到最高解锁点", 390),
        ];
        assert!(locate(&lines, 1920, 1080).target.is_none());
        lines.extend([row("最高解锁点", 390), row("最高解锁点", 395)]);
        assert!(locate(&lines, 1920, 1080).target.is_none());
        assert!(
            locate(&[row("最高解锁点", 390)], 1920, 1080)
                .target
                .is_none()
        );
    }
    #[test]
    fn rejects_misalignment() {
        let mut lines = [row("最近的安全位置", 310), row("最高解锁点", 390)];
        lines[1].x += 300;
        assert!(locate(&lines, 1920, 1080).target.is_none());
    }
}
