use std::collections::HashMap;

#[derive(Debug, Clone)]
struct Directive {
    kind: DirectiveKind,
    selector: String,
    args: HashMap<String, String>,
    flags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DirectiveKind {
    Style,
    StyleProp,
    Slot,
    SlotHeight,
}

impl Directive {
    fn has_flag(&self, name: &str) -> bool {
        self.flags.iter().any(|f| f == name) || self.args.contains_key(name)
    }

    fn arg(&self, name: &str) -> Option<&str> {
        self.args.get(name).map(|s| s.as_str())
    }
}

fn tokenize_directive_args(rest: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = rest.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let mut tok = String::new();
        while i < chars.len() && !chars[i].is_whitespace() {
            if chars[i] == '"' || chars[i] == '\'' {
                let q = chars[i];
                i += 1;
                while i < chars.len() && chars[i] != q {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                    }
                    tok.push(chars[i]);
                    i += 1;
                }
                if i < chars.len() {
                    i += 1;
                }
            } else {
                tok.push(chars[i]);
                i += 1;
            }
        }
        if !tok.is_empty() {
            out.push(tok);
        }
    }
    out
}

fn parse_directive(line: &str) -> Option<Directive> {
    let trimmed = line.trim();
    let body = trimmed.strip_prefix("//")?.trim();
    let (kind, rest) = if let Some(r) = body.strip_prefix("@style-prop") {
        if r.is_empty() || !r.starts_with(char::is_whitespace) {
            return None;
        }
        (DirectiveKind::StyleProp, r.trim())
    } else if let Some(r) = body.strip_prefix("@style") {
        if r.is_empty() || !r.starts_with(char::is_whitespace) {
            return None;
        }
        (DirectiveKind::Style, r.trim())
    } else if let Some(r) = body.strip_prefix("@slot-height") {
        if r.is_empty() || !r.starts_with(char::is_whitespace) {
            return None;
        }
        (DirectiveKind::SlotHeight, r.trim())
    } else {
        let r = body.strip_prefix("@slot")?;
        if r.is_empty() || !r.starts_with(char::is_whitespace) {
            return None;
        }
        (DirectiveKind::Slot, r.trim())
    };

    let tokens = tokenize_directive_args(rest);
    if tokens.is_empty() {
        return None;
    }

    let selector = tokens[0].clone();
    let mut args = HashMap::new();
    let mut flags = Vec::new();
    for tok in &tokens[1..] {
        if let Some((k, v)) = tok.split_once('=') {
            args.insert(k.to_owned(), v.to_owned());
        } else {
            flags.push(tok.clone());
        }
    }

    Some(Directive {
        kind,
        selector,
        args,
        flags,
    })
}

fn find_matching_brace(src: &str, open_idx: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut i = open_idx;
    let mut depth = 0i32;
    let mut in_str: Option<u8> = None;
    let mut in_line_comment = false;
    let mut in_block_comment = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_line_comment {
            if b == b'\n' {
                in_line_comment = false;
            }
            i += 1;
            continue;
        }
        if in_block_comment {
            if b == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                in_block_comment = false;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if let Some(q) = in_str {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() {
            if bytes[i + 1] == b'/' {
                in_line_comment = true;
                i += 2;
                continue;
            }
            if bytes[i + 1] == b'*' {
                in_block_comment = true;
                i += 2;
                continue;
            }
        }
        if b == b'"' || b == b'\'' {
            in_str = Some(b);
            i += 1;
            continue;
        }
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn brace_delta(line: &str) -> (i32, i32) {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut in_str: Option<u8> = None;
    let mut delta = 0i32;
    let mut min_delta = 0i32;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_str {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            break;
        }
        if b == b'"' || b == b'\'' {
            in_str = Some(b);
            i += 1;
            continue;
        }
        if b == b'{' {
            delta += 1;
        } else if b == b'}' {
            delta -= 1;
            if delta < min_delta {
                min_delta = delta;
            }
        }
        i += 1;
    }
    (delta, min_delta)
}

fn is_new_qml_statement_start(trimmed: &str) -> bool {
    if trimmed.is_empty()
        || trimmed.starts_with("//")
        || trimmed.starts_with("/*")
        || trimmed.starts_with('}')
        || trimmed.starts_with("readonly ")
        || trimmed.starts_with("required ")
        || trimmed.starts_with("default ")
        || trimmed.starts_with("property ")
        || trimmed.starts_with("signal ")
        || trimmed.starts_with("function ")
        || trimmed.starts_with("Behavior ")
        || trimmed.starts_with("Component ")
        || trimmed.starts_with("component ")
    {
        return true;
    }
    if trimmed.ends_with('{') && !trimmed.contains(':') {
        return true;
    }
    if let Some((lhs, _)) = trimmed.split_once(':') {
        let lhs = lhs.trim();
        if !lhs.is_empty()
            && lhs
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
            && lhs
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        {
            return true;
        }
    }
    false
}

fn collect_property_value(lines: &[String], start_idx: usize) -> (String, usize) {
    let first = &lines[start_idx];
    let Some(colon_pos) = first.find(':') else {
        return (String::new(), start_idx);
    };
    let base_indent = first.len() - first.trim_start().len();
    let mut parts = vec![first[colon_pos + 1..].trim().to_owned()];
    let (mut depth, _) = brace_delta(&first[colon_pos + 1..]);
    let mut end_idx = start_idx;

    while end_idx + 1 < lines.len() {
        let next = &lines[end_idx + 1];
        let next_trimmed = next.trim();
        let next_indent = next.len() - next.trim_start().len();

        if depth > 0 {
            end_idx += 1;
            parts.push(next.clone());
            let (d, _) = brace_delta(next);
            depth += d;
            continue;
        }

        if next_trimmed.is_empty() {
            break;
        }

        let is_continuation_token = next_trimmed.starts_with('?')
            || next_trimmed.starts_with(':')
            || next_trimmed.starts_with("&&")
            || next_trimmed.starts_with("||")
            || next_trimmed.starts_with('+')
            || next_trimmed.starts_with('-')
            || next_trimmed.starts_with('*')
            || next_trimmed.starts_with('/')
            || next_trimmed.starts_with('.')
            || next_trimmed.starts_with(')');

        if next_indent > base_indent
            && (is_continuation_token || !is_new_qml_statement_start(next_trimmed))
        {
            end_idx += 1;
            parts.push(next_trimmed.to_owned());
            let (d, _) = brace_delta(next);
            depth += d;
        } else {
            break;
        }
    }

    let joined = if parts.len() > 1 && parts[0].starts_with('{') {
        parts.join("\n")
    } else {
        parts.join(" ")
    };
    (joined, end_idx)
}

fn split_prop_decl(line: &str) -> Option<(String, String)> {
    let indent_len = line.len() - line.trim_start().len();
    let indent = &line[..indent_len];
    let trimmed = &line[indent_len..];
    let colon = trimmed.find(':')?;
    let lhs = trimmed[..colon].trim();
    if lhs.is_empty() || lhs.starts_with("//") {
        return None;
    }
    let prop_name = lhs.split_whitespace().last()?.to_owned();
    if !prop_name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
    {
        return None;
    }
    Some((format!("{indent}{lhs}:"), prop_name))
}

fn escape_js_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn style_color(sel: &str, prop: &str, fallback: &str) -> String {
    format!(
        "Theme.styleColor(\"{}\", \"{}\", {})",
        escape_js_str(sel),
        escape_js_str(prop),
        fallback
    )
}

fn style_int(sel: &str, prop: &str, fallback: &str) -> String {
    format!(
        "Theme.styleInt(\"{}\", \"{}\", {})",
        escape_js_str(sel),
        escape_js_str(prop),
        fallback
    )
}

fn style_num(sel: &str, prop: &str, fallback: &str) -> String {
    format!(
        "Theme.styleNum(\"{}\", \"{}\", {})",
        escape_js_str(sel),
        escape_js_str(prop),
        fallback
    )
}

fn style_bool(sel: &str, prop: &str, fallback: &str) -> String {
    format!(
        "Theme.styleBool(\"{}\", \"{}\", {})",
        escape_js_str(sel),
        escape_js_str(prop),
        fallback
    )
}

fn style_weight(sel: &str, fallback: &str) -> String {
    format!(
        "Theme.styleFontWeight(\"{}\", {})",
        escape_js_str(sel),
        fallback
    )
}

fn build_state_radius(d: &Directive, orig: &str, clamp_to_half_height: bool) -> String {
    let sel = &d.selector;
    let base_fallback = if let Some(fb) = d.arg("radius-fallback") {
        style_int(fb, "borderRadius", orig)
    } else {
        orig.to_owned()
    };
    let base = style_int(sel, "borderRadius", &base_fallback);

    let mut expr = base.clone();
    if let Some(hover) = d.arg("hover") {
        let h_val = style_int(&format!("{sel}:hover"), "borderRadius", &base);
        expr = format!("({hover}) ? {h_val} : {expr}");
    }
    if let Some(selected) = d.arg("selected") {
        let s_val = style_int(&format!("{sel}:selected"), "borderRadius", &base);
        expr = format!("({selected}) ? {s_val} : ({expr})");
    }
    if let Some(pressed) = d.arg("pressed") {
        let p_fb = if let Some(fb) = d.arg("radius-fallback") {
            style_int(&format!("{fb}:active"), "borderRadius", &base)
        } else {
            base.clone()
        };
        let p_val = style_int(&format!("{sel}:active"), "borderRadius", &p_fb);
        expr = format!("({pressed}) ? {p_val} : ({expr})");
    }
    if clamp_to_half_height || d.has_flag("radius-cap") {
        format!("Math.min(height / 2, {expr})")
    } else {
        expr
    }
}

fn build_state_color(d: &Directive, css_prop: &str, orig: &str) -> String {
    let sel = &d.selector;
    let base = style_color(sel, css_prop, orig);

    let mut expr = base.clone();
    if let Some(hover) = d.arg("hover") {
        let h_fb = if d.has_flag("hover-fallback-base") {
            base.clone()
        } else {
            orig.to_owned()
        };
        let h_val = style_color(&format!("{sel}:hover"), css_prop, &h_fb);
        expr = format!("({hover}) ? {h_val} : Theme.fadeFrom({expr}, {h_val})");
    }
    if let Some(pressed) = d.arg("pressed")
        && d.has_flag("active-color")
    {
        let p_val = style_color(&format!("{sel}:active"), css_prop, orig);
        expr = format!("({pressed}) ? {p_val} : ({expr})");
    }
    if let Some(selected) = d.arg("selected") {
        let s_val = style_color(&format!("{sel}:selected"), css_prop, orig);
        expr = format!("({selected}) ? {s_val} : ({expr})");
    }
    expr
}

fn transform_style_prop(d: &Directive, lhs: &str, orig_val: &str) -> String {
    let css_prop = d.flags.first().map(|s| s.as_str()).unwrap_or("background");
    let ty = d.arg("type").unwrap_or(match css_prop {
        "background" | "color" | "borderColor" | "shadowColor" | "accentColor" => "color",
        "borderRadius" | "borderWidth" | "width" | "height" | "fontSize" | "paddingLeft" => "int",
        "fontWeight" => "weight",
        "shadow" => "bool",
        _ => "num",
    });

    let wrapped = match ty {
        "color" => style_color(&d.selector, css_prop, orig_val),
        "int" => style_int(&d.selector, css_prop, orig_val),
        "weight" => style_weight(&d.selector, orig_val),
        "bool" => style_bool(&d.selector, css_prop, orig_val),
        _ => style_num(&d.selector, css_prop, orig_val),
    };

    let mut final_expr = wrapped;
    if let Some(min_v) = d.arg("min") {
        final_expr = format!("Math.max({min_v}, {final_expr})");
    }
    if let Some(max_v) = d.arg("max") {
        final_expr = format!("Math.min({max_v}, {final_expr})");
    }
    format!("{lhs} {final_expr}")
}

fn transform_style_block(d: &Directive, block_src: &str) -> String {
    let Some(open_idx) = block_src.find('{') else {
        return block_src.to_owned();
    };
    let Some(close_idx) = find_matching_brace(block_src, open_idx) else {
        return block_src.to_owned();
    };

    let header = &block_src[..=open_idx];
    let inner = &block_src[open_idx + 1..close_idx];
    let tail = &block_src[close_idx..];

    let inner_preprocessed = preprocess_qml(inner);
    let lines: Vec<String> = inner_preprocessed.lines().map(|l| l.to_owned()).collect();
    let kind = d.arg("kind").unwrap_or_else(|| {
        let ht = header.trim_start();
        if ht.starts_with("Text") || ht.starts_with("Label") {
            "text"
        } else if ht.starts_with("SvgIcon") {
            "icon"
        } else if ht.starts_with("RectShadow") {
            "shadow"
        } else if ht.starts_with("GlassBackdrop") {
            "backdrop"
        } else {
            "surface"
        }
    });
    let sel = &d.selector;

    let mut out_lines: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut i = 0;
    let mut has_radius_behavior = false;
    let mut has_color_behavior = false;
    let mut has_visible = false;
    let mut has_offset_x = false;
    let mut prop_indent = String::new();

    for l in &lines {
        let t = l.trim();
        if t.starts_with("Behavior on radius") {
            has_radius_behavior = true;
        }
        if t.starts_with("Behavior on color") {
            has_color_behavior = true;
        }
    }

    while i < lines.len() {
        let line = &lines[i];
        let trimmed = line.trim();

        if depth == 0 {
            if prop_indent.is_empty() && !trimmed.is_empty() && !trimmed.starts_with("//") {
                let n = line.len() - line.trim_start().len();
                prop_indent = line[..n].to_owned();
            }

            if let Some((lhs, prop_name)) = split_prop_decl(line) {
                let (val, end_idx) = collect_property_value(&lines, i);
                let replaced = match kind {
                    "shadow" => match prop_name.as_str() {
                        "visible" => {
                            has_visible = true;
                            Some(format!(
                                "{lhs} ({val}) && {}",
                                style_bool(sel, "shadow", "true")
                            ))
                        }
                        "radius" => {
                            if d.has_flag("keep-radius") {
                                None
                            } else {
                                Some(format!("{lhs} {}", style_int(sel, "borderRadius", &val)))
                            }
                        }
                        "offsetX" => {
                            has_offset_x = true;
                            Some(format!("{lhs} {}", style_num(sel, "shadowX", &val)))
                        }
                        "offsetY" => Some(format!("{lhs} {}", style_num(sel, "shadowY", &val))),
                        "blur" => Some(format!("{lhs} {}", style_num(sel, "shadowBlur", &val))),
                        "spread" => {
                            if d.has_flag("keep-spread") {
                                None
                            } else {
                                Some(format!("{lhs} {}", style_num(sel, "shadowSpread", &val)))
                            }
                        }
                        "color" => Some(format!("{lhs} {}", style_color(sel, "shadowColor", &val))),
                        _ => None,
                    },
                    "backdrop" => match prop_name.as_str() {
                        "visible" => {
                            let blur_fb = d.arg("blur-default").unwrap_or("1.0");
                            Some(format!(
                                "{lhs} ({val}) && {} > 0.001",
                                style_num(sel, "backdropBlur", blur_fb)
                            ))
                        }
                        "blurStrength" => {
                            Some(format!("{lhs} {}", style_num(sel, "backdropBlur", &val)))
                        }
                        "saturation" => Some(format!(
                            "{lhs} {}",
                            style_num(sel, "backdropSaturation", &val)
                        )),
                        "cornerRadius" => {
                            if d.has_flag("keep-radius") {
                                None
                            } else {
                                Some(format!("{lhs} {}", style_int(sel, "borderRadius", &val)))
                            }
                        }
                        _ => None,
                    },
                    "text" => match prop_name.as_str() {
                        "color" => Some(format!("{lhs} {}", build_state_color(d, "color", &val))),
                        "font.weight" => {
                            if let Some(selected) = d.arg("selected") {
                                let sw = style_weight(&format!("{sel}:selected"), "Font.DemiBold");
                                let bw = style_weight(sel, &val);
                                Some(format!("{lhs} ({selected}) ? {sw} : {bw}"))
                            } else {
                                Some(format!("{lhs} {}", style_weight(sel, &val)))
                            }
                        }
                        "font.pixelSize" => {
                            Some(format!("{lhs} {}", style_int(sel, "fontSize", &val)))
                        }
                        "font.letterSpacing" => {
                            Some(format!("{lhs} {}", style_num(sel, "letterSpacing", &val)))
                        }
                        "opacity" => Some(format!("{lhs} {}", style_num(sel, "opacity", &val))),
                        "visible" => Some(format!(
                            "{lhs} ({val}) && {}",
                            style_bool(sel, "visible", "true")
                        )),
                        "text" => {
                            if d.has_flag("transform") {
                                Some(format!(
                                    "{lhs} Theme.applyTextTransform(\"{}\", {val})",
                                    escape_js_str(sel)
                                ))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    },
                    "icon" => match prop_name.as_str() {
                        "iconColor" => {
                            let expr = if let Some(selected) = d.arg("selected") {
                                let s_sel = d.arg("selected-selector").unwrap_or("");
                                let s_expr = if !s_sel.is_empty() {
                                    style_color(s_sel, "color", &val)
                                } else {
                                    style_color(&format!("{sel}:selected"), "color", &val)
                                };
                                let b_expr = if d.has_flag("selected-only") {
                                    val.clone()
                                } else {
                                    style_color(sel, "color", &val)
                                };
                                format!("({selected}) ? {s_expr} : {b_expr}")
                            } else {
                                build_state_color(d, "color", &val)
                            };
                            Some(format!("{lhs} {expr}"))
                        }
                        "opacity" => Some(format!("{lhs} {}", style_num(sel, "opacity", &val))),
                        "visible" => Some(format!(
                            "{lhs} ({val}) && {}",
                            style_bool(sel, "visible", "true")
                        )),
                        _ => None,
                    },
                    "transport-icon" => match prop_name.as_str() {
                        "iconColor" => {
                            let active = d.arg("active").unwrap_or("false");
                            let mut expr = format!(
                                "({active}) ? {} : {}",
                                style_color(&format!("{sel}:selected"), "color", &val),
                                val
                            );
                            if let Some(tonal) = d.arg("tonal") {
                                let t_col = style_color(sel, "color", &val);
                                expr = format!("({tonal}) ? {t_col} : ({expr})");
                            }
                            if let Some(hero) = d.arg("hero") {
                                let h_col = style_color(&format!("{sel} > .hero"), "color", &val);
                                expr = format!("({hero}) ? {h_col} : ({expr})");
                            }
                            Some(format!("{lhs} {expr}"))
                        }
                        _ => None,
                    },
                    "transport" => match prop_name.as_str() {
                        "radius" => {
                            let active = d.arg("active").unwrap_or("false");
                            let pressed = d.arg("pressed").unwrap_or("false");
                            let base_r = style_int(sel, "borderRadius", &val);
                            let sel_r =
                                style_int(&format!("{sel}:selected"), "borderRadius", &base_r);
                            let act_r =
                                style_int(&format!("{sel}:active"), "borderRadius", &base_r);
                            let mut expr = format!(
                                "({pressed}) ? {act_r} : (({active}) ? {sel_r} : {base_r})"
                            );
                            if let Some(hero) = d.arg("hero") {
                                let h_base =
                                    style_int(&format!("{sel} > .hero"), "borderRadius", &val);
                                let h_act = style_int(
                                    &format!("{sel} > .hero:active"),
                                    "borderRadius",
                                    &h_base,
                                );
                                expr = format!(
                                    "({hero}) ? (({pressed}) ? {h_act} : {h_base}) : ({expr})"
                                );
                            }
                            Some(format!("{lhs} Math.min(height / 2, {expr})"))
                        }
                        "color" => {
                            let enabled = d.arg("enabled").unwrap_or("true");
                            let active = d.arg("active").unwrap_or("false");
                            let pressed = d.arg("pressed").unwrap_or("false");
                            let hovered = d.arg("hovered").unwrap_or("false");
                            let orig_wrapped = format!("({val})");
                            let hov_c =
                                style_color(&format!("{sel}:hover"), "background", &orig_wrapped);
                            let act_c = style_color(&format!("{sel}:active"), "background", &hov_c);
                            let sel_c = style_color(
                                &format!("{sel}:selected"),
                                "background",
                                &orig_wrapped,
                            );
                            let sel_act_c = style_color(
                                &format!("{sel}:selected:active"),
                                "background",
                                &sel_c,
                            );
                            let mut expr = format!(
                                "({active}) ? (({pressed}) ? {sel_act_c} : {sel_c}) : (({pressed}) ? {act_c} : (({hovered}) ? {hov_c} : Theme.fadeFrom(\"transparent\", {hov_c})))"
                            );
                            if let Some(tonal) = d.arg("tonal") {
                                let t_base = style_color(sel, "background", &orig_wrapped);
                                let t_hov =
                                    style_color(&format!("{sel}:hover"), "background", &t_base);
                                let t_act =
                                    style_color(&format!("{sel}:active"), "background", &t_hov);
                                expr = format!(
                                    "({tonal}) ? (({pressed}) ? {t_act} : (({hovered}) ? {t_hov} : Theme.fadeFrom({t_base}, {t_hov}))) : ({expr})"
                                );
                            }
                            if let Some(hero) = d.arg("hero") {
                                let h_base = style_color(
                                    &format!("{sel} > .hero"),
                                    "background",
                                    &orig_wrapped,
                                );
                                let h_hov = style_color(
                                    &format!("{sel} > .hero:hover"),
                                    "background",
                                    &h_base,
                                );
                                let h_act = style_color(
                                    &format!("{sel} > .hero:active"),
                                    "background",
                                    &h_base,
                                );
                                expr = format!(
                                    "({hero}) ? (({pressed}) ? {h_act} : (({hovered}) ? {h_hov} : {h_base})) : ({expr})"
                                );
                            }
                            Some(format!("{lhs} !({enabled}) ? \"transparent\" : ({expr})"))
                        }
                        _ => None,
                    },
                    _ => match prop_name.as_str() {
                        "radius" => {
                            if d.has_flag("keep-radius") {
                                None
                            } else {
                                Some(format!("{lhs} {}", build_state_radius(d, &val, true)))
                            }
                        }
                        "cornerRadius" => {
                            if d.has_flag("keep-radius") {
                                None
                            } else {
                                Some(format!("{lhs} {}", build_state_radius(d, &val, false)))
                            }
                        }
                        "color" => {
                            if d.has_flag("keep-color")
                                || (d.has_flag("skip-transparent")
                                    && val.trim() == "\"transparent\"")
                            {
                                None
                            } else if d.has_flag("gradient") {
                                let s = escape_js_str(sel);
                                if val.trim_start().starts_with('{') {
                                    if let Some(brace_pos) = val.find('{') {
                                        let before = &val[..=brace_pos];
                                        let after = &val[brace_pos + 1..];
                                        let bg_fallback = d
                                            .arg("gradient-fallback")
                                            .unwrap_or("Theme.playerBackground");
                                        let bg = style_color(sel, "background", bg_fallback);
                                        Some(format!(
                                            "{lhs} {before}\n                if (Theme.styleObj(\"{s}\", \"backgroundGradient\")) return \"transparent\"\n                if (Theme.hasStyle(\"{s}\", \"background\")) return {bg}{after}"
                                        ))
                                    } else {
                                        None
                                    }
                                } else {
                                    let bg_fallback = d.arg("gradient-fallback").unwrap_or(&val);
                                    Some(format!(
                                        "{lhs} Theme.styleObj(\"{s}\", \"backgroundGradient\") ? \"transparent\" : (Theme.hasStyle(\"{s}\", \"background\") ? {bg} : ({val}))",
                                        bg = style_color(sel, "background", bg_fallback),
                                    ))
                                }
                            } else {
                                Some(format!(
                                    "{lhs} {}",
                                    build_state_color(d, "background", &val)
                                ))
                            }
                        }
                        "border.width" => {
                            let expr = if let Some(focus) = d.arg("focus") {
                                format!(
                                    "({focus}) ? {} : {}",
                                    style_int(&format!("{sel}:focus"), "borderWidth", "2"),
                                    style_int(sel, "borderWidth", "1")
                                )
                            } else if let Some(selected) = d.arg("selected") {
                                if d.has_flag("selected-border") {
                                    format!(
                                        "({selected}) ? {} : {}",
                                        style_int(&format!("{sel}:selected"), "borderWidth", &val),
                                        style_int(sel, "borderWidth", &val)
                                    )
                                } else {
                                    style_int(sel, "borderWidth", &val)
                                }
                            } else {
                                style_int(sel, "borderWidth", &val)
                            };
                            Some(format!("{lhs} {expr}"))
                        }
                        "border.color" => {
                            let expr = if let Some(selected) = d.arg("selected") {
                                if d.has_flag("selected-border") {
                                    format!(
                                        "({selected}) ? {} : {}",
                                        style_color(
                                            &format!("{sel}:selected"),
                                            "borderColor",
                                            &val
                                        ),
                                        style_color(sel, "borderColor", &val)
                                    )
                                } else {
                                    style_color(sel, "borderColor", &val)
                                }
                            } else {
                                style_color(sel, "borderColor", &val)
                            };
                            Some(format!("{lhs} {expr}"))
                        }
                        "height" | "Layout.preferredHeight" => {
                            if let Some(hspec) = d.arg("height") {
                                let mut expr = style_int(sel, "height", &val);
                                for part in hspec.split(',') {
                                    if let Some(mn) = part.strip_prefix("min:") {
                                        expr = format!("Math.max({mn}, {expr})");
                                    } else if let Some(mx) = part.strip_prefix("max:") {
                                        expr = format!("Math.min({mx}, {expr})");
                                    }
                                }
                                Some(format!("{lhs} {expr}"))
                            } else {
                                None
                            }
                        }
                        "visible" => Some(format!(
                            "{lhs} ({val}) && {}",
                            style_bool(sel, "visible", "true")
                        )),
                        "opacity" => Some(format!("{lhs} {}", style_num(sel, "opacity", &val))),
                        "spacing" => Some(format!("{lhs} {}", style_int(sel, "gap", &val))),
                        "scale" => {
                            if let Some(hover) = d.arg("hover") {
                                let s_expr = style_num(&format!("{sel}:hover"), "scale", "1.0");
                                Some(format!(
                                    "{lhs} ({val}) !== 1.0 ? ({val}) : (({hover}) ? {s_expr} : 1.0)"
                                ))
                            } else {
                                Some(format!("{lhs} {}", style_num(sel, "scale", &val)))
                            }
                        }
                        _ => None,
                    },
                };

                if let Some(new_line) = replaced {
                    out_lines.push(new_line);
                    i = end_idx + 1;
                    continue;
                }
            }
        }

        let (delta, _) = brace_delta(line);
        depth += delta;
        out_lines.push(line.clone());
        i += 1;
    }

    if prop_indent.is_empty() {
        prop_indent = "    ".to_owned();
    }

    let mut injections: Vec<String> = Vec::new();

    if kind == "shadow" {
        if !has_visible {
            injections.push(format!(
                "{prop_indent}visible: {}",
                style_bool(sel, "shadow", "true")
            ));
        }
        if !has_offset_x {
            injections.push(format!(
                "{prop_indent}offsetX: {}",
                style_num(sel, "shadowX", "0")
            ));
        }
    }

    if d.has_flag("morph") {
        let ms = d.arg("morph-ms").unwrap_or("180");
        let ms_sel = d.arg("morph-selector").unwrap_or(sel);
        if !has_radius_behavior {
            injections.push(format!(
                "{prop_indent}Behavior on radius {{ enabled: !Theme.effectiveReducedMotion; NumberAnimation {{ duration: Theme.styleTransitionMs(\"{}\", {ms}); easing.type: Easing.OutCubic }} }}",
                escape_js_str(ms_sel)
            ));
        }
        if !has_color_behavior {
            injections.push(format!(
                "{prop_indent}Behavior on color {{ enabled: !Theme.effectiveReducedMotion; ColorAnimation {{ duration: 120; easing.type: Easing.OutCubic }} }}"
            ));
        }
    }

    if d.has_flag("gradient") {
        let cr = d.arg("gradient-radius").unwrap_or("radius");
        let vis_extra = d
            .arg("gradient-visible")
            .map(|v| format!("({v}) && "))
            .unwrap_or_default();
        injections.push(format!(
            "{prop_indent}CssGradientLayer {{\n{prop_indent}    anchors.fill: parent\n{prop_indent}    visible: {vis_extra}Theme.styleObj(\"{s}\", \"backgroundGradient\") !== null\n{prop_indent}    gradientSpec: Theme.styleObj(\"{s}\", \"backgroundGradient\")\n{prop_indent}    cornerRadius: {cr}\n{prop_indent}}}",
            s = escape_js_str(sel)
        ));
    }

    if !injections.is_empty() {
        out_lines.extend(injections);
    }

    format!("{header}\n{}\n{tail}", out_lines.join("\n"))
}

fn build_slot_loader(d: &Directive, indent: &str, root_is_layout: bool) -> String {
    let slot_name = &d.selector;
    let loader_id = d.arg("id").unwrap_or("customSlotLoader");
    let css_sel = d.arg("selector").unwrap_or(slot_name);
    let mut bindings = Vec::new();

    match slot_name.as_str() {
        "Switch" => {
            let checked = d.arg("checked").unwrap_or("checked");
            let pressed = d.arg("pressed").unwrap_or("swMouse.pressed");
            let hovered = d.arg("hovered").unwrap_or("swMouse.containsMouse");
            bindings.push(format!(
                "if (item.hasOwnProperty(\"checked\")) item.checked = Qt.binding(() => {checked})"
            ));
            bindings.push(format!(
                "if (item.hasOwnProperty(\"pressed\")) item.pressed = Qt.binding(() => {pressed})"
            ));
            bindings.push(format!(
                "if (item.hasOwnProperty(\"hovered\")) item.hovered = Qt.binding(() => {hovered})"
            ));
            bindings.push(format!("if (item.hasOwnProperty(\"checkedTrackColor\")) item.checkedTrackColor = Qt.binding(() => {})", style_color(&format!("{css_sel}:selected"), "background", "Theme.accentColor")));
            bindings.push(format!("if (item.hasOwnProperty(\"uncheckedTrackColor\")) item.uncheckedTrackColor = Qt.binding(() => {})", style_color(css_sel, "background", "Theme.isDark ? \"#2dffffff\" : \"#24000000\"")));
            bindings.push(format!("if (item.hasOwnProperty(\"uncheckedBorderColor\")) item.uncheckedBorderColor = Qt.binding(() => {})", style_color(css_sel, "borderColor", "Theme.systemTertiary")));
            bindings.push(format!("if (item.hasOwnProperty(\"checkedThumbColor\")) item.checkedThumbColor = Qt.binding(() => {})", style_color(&format!("{css_sel}:selected::thumb"), "background", "\"#ffffff\"")));
            bindings.push(format!("if (item.hasOwnProperty(\"checkedThumbHoverColor\")) item.checkedThumbHoverColor = Qt.binding(() => {})", style_color(&format!("{css_sel}:selected:hover::thumb"), "background", &style_color(&format!("{css_sel}:selected::thumb"), "background", "\"#ffffff\""))));
            bindings.push(format!("if (item.hasOwnProperty(\"uncheckedThumbColor\")) item.uncheckedThumbColor = Qt.binding(() => {})", style_color(&format!("{css_sel}::thumb"), "background", "\"#ffffff\"")));
            bindings.push(format!("if (item.hasOwnProperty(\"uncheckedThumbHoverColor\")) item.uncheckedThumbHoverColor = Qt.binding(() => {})", style_color(&format!("{css_sel}:hover::thumb"), "background", &style_color(&format!("{css_sel}::thumb"), "background", "\"#ffffff\""))));
            bindings.push(format!("if (item.hasOwnProperty(\"checkIconColor\")) item.checkIconColor = Qt.binding(() => {})", style_color(&format!("{css_sel}:selected::icon"), "color", "Theme.accentColor")));
            bindings.push("if (item.hasOwnProperty(\"reducedMotion\")) item.reducedMotion = Qt.binding(() => Theme.effectiveReducedMotion)".to_owned());
        }
        "Slider" => {
            let frac = d.arg("fraction").unwrap_or("0");
            let pressed = d.arg("pressed").unwrap_or("false");
            let hovered = d.arg("hovered").unwrap_or("false");
            let track_h = d.arg("trackHeight").unwrap_or("16");
            let handle_h = d.arg("handleHeight").unwrap_or("24");
            let raw_inactive = d
                .arg("inactiveFallback")
                .unwrap_or("Theme.isDark ? \"#28ffffff\" : \"#20000000\"");
            let inactive_fb = if raw_inactive.starts_with('#') {
                format!("\"{}\"", escape_js_str(raw_inactive))
            } else {
                raw_inactive.to_owned()
            };
            bindings.push(format!(
                "if (item.hasOwnProperty(\"fraction\")) item.fraction = Qt.binding(() => {frac})"
            ));
            bindings.push(format!(
                "if (item.hasOwnProperty(\"pressed\")) item.pressed = Qt.binding(() => {pressed})"
            ));
            bindings.push(format!(
                "if (item.hasOwnProperty(\"hovered\")) item.hovered = Qt.binding(() => {hovered})"
            ));
            bindings.push(format!("if (item.hasOwnProperty(\"trackHeight\")) item.trackHeight = Qt.binding(() => Math.min({track_h}, {}))", style_int(css_sel, "height", track_h)));
            bindings.push(format!("if (item.hasOwnProperty(\"handleHeight\")) item.handleHeight = Qt.binding(() => Math.min({handle_h}, {}))", style_int(&format!("{css_sel}::thumb"), "height", handle_h)));
            bindings.push(format!(
                "if (item.hasOwnProperty(\"activeColor\")) item.activeColor = Qt.binding(() => {})",
                style_color(
                    &format!("{css_sel}::track:active"),
                    "background",
                    "Theme.accentColor"
                )
            ));
            bindings.push(format!("if (item.hasOwnProperty(\"inactiveColor\")) item.inactiveColor = Qt.binding(() => {})", style_color(&format!("{css_sel}::track"), "background", &inactive_fb)));
            bindings.push(format!(
                "if (item.hasOwnProperty(\"thumbColor\")) item.thumbColor = Qt.binding(() => {})",
                style_color(
                    &format!("{css_sel}::thumb"),
                    "background",
                    "Theme.accentColor"
                )
            ));
            bindings.push("if (item.hasOwnProperty(\"reducedMotion\")) item.reducedMotion = Qt.binding(() => Theme.effectiveReducedMotion)".to_owned());
        }
        "ProgressSlider" => {
            let frac = d.arg("fraction").unwrap_or("0");
            let playing = d.arg("isPlaying").unwrap_or("false");
            let loading = d.arg("isLoading").unwrap_or("false");
            let scrubbing = d.arg("isScrubbing").unwrap_or("false");
            let pressed = d.arg("pressed").unwrap_or("false");
            let dur = d.arg("durationMs").unwrap_or("0");
            let track_h = d.arg("trackHeight").unwrap_or("6");
            let handle_h = d.arg("handleHeight").unwrap_or("18");
            let raw_inactive = d.arg("inactiveFallback").unwrap_or("\"#38ffffff\"");
            let inactive_fb = if raw_inactive.starts_with('#') {
                format!("\"{}\"", escape_js_str(raw_inactive))
            } else {
                raw_inactive.to_owned()
            };
            let win_active = d.arg("windowActive").unwrap_or("true");
            bindings.push(format!(
                "if (item.hasOwnProperty(\"fraction\")) item.fraction = Qt.binding(() => {frac})"
            ));
            bindings.push(format!("if (item.hasOwnProperty(\"isPlaying\")) item.isPlaying = Qt.binding(() => {playing})"));
            bindings.push(format!("if (item.hasOwnProperty(\"isLoading\")) item.isLoading = Qt.binding(() => {loading})"));
            bindings.push(format!("if (item.hasOwnProperty(\"isScrubbing\")) item.isScrubbing = Qt.binding(() => {scrubbing})"));
            bindings.push(format!(
                "if (item.hasOwnProperty(\"pressed\")) item.pressed = Qt.binding(() => {pressed})"
            ));
            bindings.push(format!(
                "if (item.hasOwnProperty(\"durationMs\")) item.durationMs = Qt.binding(() => {dur})"
            ));
            if d.has_flag("fixed-metrics") {
                bindings.push(format!(
                    "if (item.hasOwnProperty(\"trackHeight\")) item.trackHeight = {track_h}"
                ));
                bindings.push(format!(
                    "if (item.hasOwnProperty(\"handleHeight\")) item.handleHeight = {handle_h}"
                ));
            } else {
                bindings.push(format!("if (item.hasOwnProperty(\"trackHeight\")) item.trackHeight = Qt.binding(() => {})", style_int(css_sel, "height", track_h)));
                bindings.push(format!("if (item.hasOwnProperty(\"handleHeight\")) item.handleHeight = Qt.binding(() => {})", style_int(&format!("{css_sel}::thumb"), "height", handle_h)));
            }
            bindings.push("if (item.hasOwnProperty(\"themeConfig\")) item.themeConfig = Qt.binding(() => Theme.themeConfigFor(Theme.activeThemeId))".to_owned());
            bindings.push(format!(
                "if (item.hasOwnProperty(\"activeColor\")) item.activeColor = Qt.binding(() => {})",
                style_color(
                    &format!("{css_sel}::track:active"),
                    "background",
                    "Theme.accentColor"
                )
            ));
            bindings.push(format!("if (item.hasOwnProperty(\"inactiveColor\")) item.inactiveColor = Qt.binding(() => {})", style_color(&format!("{css_sel}::track"), "background", &inactive_fb)));
            bindings.push(format!(
                "if (item.hasOwnProperty(\"thumbColor\")) item.thumbColor = Qt.binding(() => {})",
                style_color(
                    &format!("{css_sel}::thumb"),
                    "background",
                    "Theme.accentColor"
                )
            ));
            bindings.push("if (item.hasOwnProperty(\"reducedMotion\")) item.reducedMotion = Qt.binding(() => Theme.effectiveReducedMotion)".to_owned());
            bindings.push(format!("if (item.hasOwnProperty(\"windowActive\")) item.windowActive = Qt.binding(() => {win_active})"));
        }
        _ => {
            let mut extra: Vec<(&String, &String)> = d
                .args
                .iter()
                .filter(|(k, _)| {
                    !matches!(k.as_str(), "id" | "selector" | "slotWidth" | "slotHeight")
                })
                .collect();
            extra.sort_by(|a, b| a.0.cmp(b.0));
            for (k, v) in extra {
                bindings.push(format!(
                    "if (item.hasOwnProperty(\"{k}\")) item.{k} = Qt.binding(() => {v})"
                ));
            }
        }
    }

    let body = bindings
        .into_iter()
        .map(|b| format!("{indent}        {b}"))
        .collect::<Vec<_>>()
        .join("\n");

    let layout_or_anchors = if root_is_layout {
        format!(
            "{indent}    Layout.fillWidth: true\n\
             {indent}    Layout.fillHeight: true\n\
             {indent}    visible: status === Loader.Ready"
        )
    } else {
        format!("{indent}    anchors.fill: parent")
    };

    format!(
        "{indent}Loader {{\n\
         {indent}    id: {loader_id}\n\
         {layout_or_anchors}\n\
         {indent}    active: Theme.slotsEnabled && Boolean(Theme.activeThemeSlots && Theme.activeThemeSlots.{slot_name})\n\
         {indent}    source: active ? Theme.activeThemeSlots.{slot_name} : \"\"\n\
         {indent}    onLoaded: {{\n\
         {indent}        if (!item) return\n\
         {body}\n\
         {indent}    }}\n\
         {indent}}}"
    )
}

fn is_visual_qml_child(trimmed: &str, keep_mouse_area: bool) -> bool {
    let Some(before) = trimmed.strip_suffix('{') else {
        return false;
    };
    let ty = before.trim();
    if ty.is_empty() || !ty.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
        return false;
    }
    let base = ty
        .split(|c: char| c.is_ascii_whitespace() || c == '.')
        .next()
        .unwrap_or(ty);
    if keep_mouse_area && base == "MouseArea" {
        return false;
    }
    !matches!(
        base,
        "Connections"
            | "Timer"
            | "QtObject"
            | "Repeater"
            | "Component"
            | "Behavior"
            | "NumberAnimation"
            | "ColorAnimation"
            | "SpringAnimation"
            | "PropertyAnimation"
            | "SequentialAnimation"
            | "ParallelAnimation"
            | "PauseAnimation"
            | "ScriptAction"
            | "State"
            | "Transition"
            | "ListModel"
            | "ListElement"
            | "Action"
            | "Shortcut"
            | "FontLoader"
            | "ButtonGroup"
            | "DropShadow"
            | "ShaderEffectSource"
            | "DragHandler"
            | "TapHandler"
            | "HoverHandler"
            | "WheelHandler"
            | "PinchHandler"
            | "MediaDevices"
            | "MediaPlayer"
            | "AudioOutput"
            | "CastTvEncoder"
            | "Keys"
            | "PropertyChanges"
            | "AnchorChanges"
            | "ParentChange"
            | "StateChangeScript"
            | "Binding"
            | "Instantiator"
            | "Window"
            | "Dialog"
            | "Popup"
            | "Menu"
            | "ToolTip"
    )
}

fn transform_slot_block(d: &Directive, block_src: &str) -> String {
    let Some(open_idx) = block_src.find('{') else {
        return block_src.to_owned();
    };
    let Some(close_idx) = find_matching_brace(block_src, open_idx) else {
        return block_src.to_owned();
    };

    let header = &block_src[..=open_idx];
    let inner = &block_src[open_idx + 1..close_idx];
    let tail = &block_src[close_idx..];
    let header_trimmed = header.trim_start();
    let root_is_rect = header_trimmed.starts_with("Rectangle");
    let root_is_layout = header_trimmed.starts_with("ColumnLayout")
        || header_trimmed.starts_with("RowLayout")
        || header_trimmed.starts_with("GridLayout");
    let keep_mouse_area = matches!(d.selector.as_str(), "Switch" | "Slider" | "ProgressSlider")
        || d.arg("pressed").is_some()
        || d.arg("hovered").is_some();

    let inner_preprocessed = preprocess_qml(inner);
    let lines: Vec<String> = inner_preprocessed.lines().map(|l| l.to_owned()).collect();
    let loader_id = d.arg("id").unwrap_or("customSlotLoader");

    let mut prop_indent = String::new();
    for l in &lines {
        let t = l.trim();
        if !t.is_empty() && !t.starts_with("//") {
            let n = l.len() - l.trim_start().len();
            prop_indent = l[..n].to_owned();
            break;
        }
    }
    if prop_indent.is_empty() {
        prop_indent = "    ".to_owned();
    }

    let mut out_lines: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut in_hidden_visual = false;
    let mut visual_has_visible = false;
    let mut visual_insert_pos = 0usize;
    let mut visual_indent = String::new();
    let mut inserted_loader = false;

    for line in &lines {
        let trimmed = line.trim();
        let (delta, _) = brace_delta(line);

        if depth == 0
            && !inserted_loader
            && trimmed.ends_with('{')
            && is_visual_qml_child(trimmed, keep_mouse_area)
        {
            out_lines.push(build_slot_loader(d, &prop_indent, root_is_layout));
            out_lines.push(String::new());
            inserted_loader = true;
        }

        if depth == 0 && is_visual_qml_child(trimmed, keep_mouse_area) {
            in_hidden_visual = true;
            visual_has_visible = false;
            out_lines.push(line.clone());
            visual_insert_pos = out_lines.len();
            visual_indent = format!("{}    ", &line[..line.len() - line.trim_start().len()]);
            depth += delta;
            continue;
        }

        if in_hidden_visual && depth == 1 && trimmed.starts_with("visible:") {
            visual_has_visible = true;
            if let Some((lhs, _)) = split_prop_decl(line) {
                let rhs = trimmed.strip_prefix("visible:").unwrap().trim();
                out_lines.push(format!(
                    "{lhs} {loader_id}.status !== Loader.Ready && ({rhs})"
                ));
                depth += delta;
                continue;
            }
        }

        if in_hidden_visual && depth + delta == 0 {
            if !visual_has_visible {
                out_lines.insert(
                    visual_insert_pos,
                    format!("{visual_indent}visible: {loader_id}.status !== Loader.Ready"),
                );
            }
            in_hidden_visual = false;
        }

        if depth == 0
            && let Some((lhs, prop_name)) = split_prop_decl(line)
        {
            if root_is_rect && prop_name == "color" {
                let rhs = trimmed
                    .split_once(':')
                    .map(|(_, r)| r.trim())
                    .unwrap_or("\"transparent\"");
                out_lines.push(format!(
                    "{lhs} {loader_id}.status === Loader.Ready ? \"transparent\" : ({rhs})"
                ));
                depth += delta;
                continue;
            }
            if let Some(slot_h) = d.arg("slotHeight")
                && (prop_name == "Layout.preferredHeight" || prop_name == "height")
            {
                let rhs = trimmed
                    .split_once(':')
                    .map(|(_, r)| r.trim())
                    .unwrap_or("20");
                out_lines.push(format!(
                    "{lhs} {loader_id}.status === Loader.Ready ? {slot_h} : ({rhs})"
                ));
                depth += delta;
                continue;
            }
            if let Some(slot_w) = d.arg("slotWidth")
                && (prop_name == "Layout.preferredWidth" || prop_name == "width")
            {
                let rhs = trimmed
                    .split_once(':')
                    .map(|(_, r)| r.trim())
                    .unwrap_or("42");
                out_lines.push(format!(
                    "{lhs} {loader_id}.status === Loader.Ready ? {slot_w} : ({rhs})"
                ));
                depth += delta;
                continue;
            }
        }

        out_lines.push(line.clone());
        depth += delta;
    }

    if !inserted_loader {
        out_lines.push(build_slot_loader(d, &prop_indent, root_is_layout));
    }

    format!("{header}\n{}\n{tail}", out_lines.join("\n"))
}

pub fn preprocess_qml(src: &str) -> String {
    if !src.contains("@style") && !src.contains("@slot") {
        return src.to_owned();
    }

    let mut out = String::with_capacity(src.len() + 512);
    let mut pos = 0usize;
    let bytes = src.as_bytes();

    while pos < bytes.len() {
        let line_end = src[pos..]
            .find('\n')
            .map(|rel| pos + rel)
            .unwrap_or(bytes.len());
        let line = &src[pos..line_end];
        let next_pos = if line_end < bytes.len() {
            line_end + 1
        } else {
            bytes.len()
        };

        if let Some(directive) = parse_directive(line) {
            match directive.kind {
                DirectiveKind::Style | DirectiveKind::Slot => {
                    let rest = &src[next_pos..];
                    if let Some(rel_open) = rest.find('{') {
                        let abs_open = next_pos + rel_open;
                        if let Some(abs_close) = find_matching_brace(src, abs_open) {
                            let block = &src[next_pos..=abs_close];
                            let transformed = match directive.kind {
                                DirectiveKind::Style => transform_style_block(&directive, block),
                                DirectiveKind::Slot => transform_slot_block(&directive, block),
                                _ => unreachable!(),
                            };
                            out.push_str(&transformed);
                            pos = abs_close + 1;
                            continue;
                        }
                    }
                }
                DirectiveKind::StyleProp => {
                    let rest = &src[next_pos..];
                    let rest_lines: Vec<String> = rest.lines().map(|l| l.to_owned()).collect();
                    if !rest_lines.is_empty()
                        && let Some((lhs, _)) = split_prop_decl(&rest_lines[0])
                    {
                        let (val, end_line_idx) = collect_property_value(&rest_lines, 0);
                        out.push_str(&transform_style_prop(&directive, &lhs, &val));
                        out.push('\n');
                        let mut advance = next_pos;
                        for _ in 0..=end_line_idx {
                            if let Some(rel_nl) = src[advance..].find('\n') {
                                advance += rel_nl + 1;
                            } else {
                                advance = bytes.len();
                                break;
                            }
                        }
                        pos = advance;
                        continue;
                    }
                }
                DirectiveKind::SlotHeight => {
                    let rest = &src[next_pos..];
                    let rest_lines: Vec<String> = rest.lines().map(|l| l.to_owned()).collect();
                    if !rest_lines.is_empty()
                        && let Some((lhs, _)) = split_prop_decl(&rest_lines[0])
                    {
                        let (val, end_line_idx) = collect_property_value(&rest_lines, 0);
                        let loader_id = &directive.selector;
                        let slot_h = directive.flags.first().map(|s| s.as_str()).unwrap_or("20");
                        out.push_str(&format!(
                            "{lhs} {loader_id}.status === Loader.Ready ? {slot_h} : ({val})\n"
                        ));
                        let mut advance = next_pos;
                        for _ in 0..=end_line_idx {
                            if let Some(rel_nl) = src[advance..].find('\n') {
                                advance += rel_nl + 1;
                            } else {
                                advance = bytes.len();
                                break;
                            }
                        }
                        pos = advance;
                        continue;
                    }
                }
            }
        }

        out.push_str(line);
        if line_end < bytes.len() {
            out.push('\n');
        }
        pos = next_pos;
    }

    out
}
