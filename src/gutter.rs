use super::*;

fn action(u: &Rc<Ui>, line: i32, key: &str) {
    let b = u.view.buffer();
    let Some(mut a) = b.iter_at_line(line) else {
        return;
    };
    match key {
        "copy" => u.duplicate_line(line),
        "up" => u.shift_line(line, false),
        "down" => u.shift_line(line, true),
        "add" | "delete" => {
            let mut z = a;
            if !z.ends_line() {
                z.forward_to_line_end();
            }
            u.checkpoint(true);
            u.view.grab_focus();
            if key == "add" {
                b.insert(&mut z, "\n");
                b.place_cursor(&z);
                quick::commands(u);
            } else {
                if z.is_end() {
                    a.backward_char();
                } else {
                    z.forward_char();
                }
                b.delete(&mut a, &mut z);
                lists::normalize(&b, (line - 1).max(0), line);
                b.place_cursor(&b.iter_at_line(line).unwrap_or_else(|| b.end_iter()));
            }
        }
        _ => (),
    }
}

fn destination(view: &TextView, y: i32, source: i32) -> (i32, i32) {
    let (at, _) = view.line_at_y(y.max(0));
    let (top, h) = view.line_yrange(&at);
    let below = y >= top + h / 2;
    let slot = at.line() + i32::from(below);
    (
        slot - i32::from(slot > source),
        if below { top + h } else { top },
    )
}
