//! What lies under the board in each look, drawn by the graphics chip in one go. It moves with the board
//! and rests with it: when nothing moves, nothing is drawn.

use std::cell::OnceCell;

use bengkel_kit::theme::{Look, bg, look};
use rune::{Color, El, ElementShader, ShaderSpec, Spring, el};

use crate::camera::Camera;
use crate::looks;

/// What all of them share. The numbers are where the board is, how large it is drawn, where the lamp is, and which
/// pattern was chosen instead of the look's own: 0 for its own, 1 a grid, 2 dots, 3 lines, 4 nothing.
const SHARED: &str = r#"
fn pan() -> vec2<f32> { return vec2<f32>(rune_param(0u), rune_param(1u)); }
fn zoom() -> f32 { return max(rune_param(2u), 0.01); }
fn lamp() -> vec2<f32> { return vec2<f32>(rune_param(3u), rune_param(4u)); }
fn its_own() -> bool { return rune_param(5u) < 0.5; }
fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q = q + dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}
// Under half a step of colour, so that long soft gradients have no visible rings.
fn grain(p: vec2<f32>) -> f32 { return (hash(floor(p)) - 0.5) / 160.0; }
fn light(p: vec2<f32>, reach: f32) -> f32 {
    let d = distance(p, lamp()) / reach;
    return 1.0 / (1.0 + d * d * 3.0) * smoothstep(1.9, 0.2, d);
}
// How close to a line, for lines this far apart: those that go down, and those that go across.
fn beside(p: vec2<f32>, gap: f32, half: f32) -> vec2<f32> {
    let d = abs(fract(p / gap + 0.5) - 0.5) * gap;
    return smoothstep(vec2<f32>(half + 0.5), vec2<f32>(half - 0.1), d);
}
fn lines(p: vec2<f32>, gap: f32, half: f32) -> f32 {
    let l = beside(p, gap, half);
    return max(l.x, l.y);
}
// About as far apart on screen however large the board is drawn: every second one goes as it shrinks.
fn steady(gap: f32) -> f32 { return gap * zoom() / pow(2.0, floor(log2(zoom()))); }
fn dots(p: vec2<f32>, gap: f32, r: f32) -> f32 {
    return smoothstep(r + 0.6, r - 0.4, length((fract(p / gap + 0.5) - 0.5) * gap));
}
// The chosen pattern in this ink, whose last number says how strong it is.
fn patterned(c: vec3<f32>, at: vec2<f32>, ink: vec4<f32>) -> vec3<f32> {
    let which = rune_param(5u);
    var on = 0.0;
    if (which < 1.5) {
        let near = 40.0 * zoom();
        on = 0.42 * smoothstep(9.0, 26.0, near) * lines(at, near, 0.45);
        on = max(on, smoothstep(7.0, 22.0, near * 5.0) * lines(at, near * 5.0, 0.6));
    } else if (which < 2.5) {
        on = 2.2 * dots(at, steady(32.0), 1.4);
    } else if (which < 3.5) {
        on = 0.85 * beside(at, steady(36.0), 0.5).y;
    }
    return mix(c, ink.rgb, min(on * ink.a, 0.9));
}
"#;

/// A painted pegboard under a warm lamp.
const PEGBOARD: &str = r#"
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = in.uv * u_rune.size;
    let l = light(p, 520.0);
    let on_board = (p - pan()) / zoom();
    let worn = noise(on_board * 0.011) * 0.6 + noise(on_board * 0.045) * 0.4;
    var c = mix(vec3<f32>(0.030, 0.041, 0.034), vec3<f32>(0.205, 0.182, 0.125), l * (0.82 + 0.3 * worn));
    c = c * (0.9 + 0.2 * worn);
    if (!its_own()) {
        c = patterned(c, p - pan(), vec4<f32>(1.0, 0.88, 0.66, 0.10 + 0.26 * l));
        return rune_from_srgb(vec4<f32>(c + grain(in.pos.xy), 1.0));
    }
    // The holes.
    let gap = steady(40.0);
    let cell = (fract((p - pan()) / gap + 0.5) - 0.5) * gap;
    let r = length(cell);
    let hole = smoothstep(3.0, 2.0, r);
    // The edge away from the lamp catches its light.
    let away = normalize(p - lamp() + vec2<f32>(0.001));
    let rim = smoothstep(4.0, 3.1, r) * smoothstep(2.2, 3.0, r) * max(dot(normalize(cell + vec2<f32>(0.0001)), away), 0.0);
    c = mix(c, c * 0.22, hole) + vec3<f32>(1.0, 0.86, 0.62) * rim * (0.05 + 0.5 * l);
    return rune_from_srgb(vec4<f32>(c + grain(in.pos.xy), 1.0));
}
"#;

/// The lamp on what lies on the board: it lifts dark surfaces and leaves words alone.
const LAMP: &str = r#"
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let l = light(in.uv * u_rune.size, 430.0);
    return rune_from_srgb(vec4<f32>(1.0, 0.86, 0.62, 0.10 * l));
}
"#;

/// Slow fields of colour. They follow the board at a sixth of its speed, so they seem far behind it.
const FIELDS: &str = r#"
fn spot(p: vec2<f32>, at: vec2<f32>, r: f32) -> f32 {
    let d = p - at;
    return exp(-dot(d, d) / (r * r));
}
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let size = u_rune.size;
    let wide = max(size.x, size.y);
    var p = (in.uv * size - 0.5 * size) / wide;
    p = p - pan() / wide * 0.16;
    // Repeats without an edge, however far the board goes.
    let q = p + 0.10 * vec2<f32>(sin(p.y * 5.0 + 1.0), sin(p.x * 4.0));
    let w = 0.5 + 0.5 * vec4<f32>(sin(q.x * 4.1 + q.y * 1.7 + 0.4), sin(q.y * 4.7 - q.x * 1.3 + 2.1),
                                  sin((q.x + q.y) * 3.3 + 4.0), sin((q.x - q.y) * 3.9 + 5.3));
    var c = vec3<f32>(0.026, 0.066, 0.118);
    c = mix(c, vec3<f32>(0.022, 0.250, 0.310), smoothstep(0.20, 1.0, w.x) * 0.80);
    c = mix(c, vec3<f32>(0.045, 0.330, 0.240), smoothstep(0.45, 1.15, w.y * w.x + 0.25 * w.y) * 0.80);
    c = mix(c, vec3<f32>(0.200, 0.165, 0.460), smoothstep(0.30, 1.0, w.z) * 0.72);
    c = mix(c, vec3<f32>(0.520, 0.215, 0.300), smoothstep(0.55, 1.0, w.w * (0.6 + 0.4 * w.z)) * 0.55);
    // Darker at the edges, where the bars are.
    let v = in.uv - 0.5;
    c = c * (1.0 - 0.55 * dot(v, v) * 2.0);
    c = patterned(c, in.uv * size - pan(), vec4<f32>(0.80, 0.94, 1.0, 0.22));
    return rune_from_srgb(vec4<f32>(c + 2.0 * grain(in.pos.xy), 1.0));
}
"#;

/// A cutting mat: a line every 40 points of the board, a stronger one every fifth.
const MAT: &str = r#"
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = in.uv * u_rune.size;
    let at = p - pan();
    let v = in.uv - vec2<f32>(0.5, 0.35);
    var c = mix(vec3<f32>(0.090, 0.400, 0.275), vec3<f32>(0.040, 0.265, 0.185), clamp(dot(v, v) * 1.9, 0.0, 1.0));
    c = c * (0.965 + 0.07 * noise(at / zoom() * 0.6));
    // Far away the thin lines fade, and every fifth takes over.
    let near = 40.0 * zoom();
    let seen = smoothstep(9.0, 26.0, near);
    let ink = vec3<f32>(0.700, 0.930, 0.760);
    if (its_own()) {
        c = mix(c, ink, 0.115 * seen * lines(at, near, 0.45));
        c = mix(c, ink, 0.27 * smoothstep(7.0, 22.0, near * 5.0) * lines(at, near * 5.0, 0.6));
    } else {
        c = patterned(c, at, vec4<f32>(ink, 0.30));
    }
    return rune_from_srgb(vec4<f32>(c + grain(in.pos.xy), 1.0));
}
"#;

/// Good paper with a dot every 32 points, as in a notebook.
const PAPER: &str = r#"
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let at = in.uv * u_rune.size - pan();
    let on_board = at / zoom();
    let v = in.uv - vec2<f32>(0.5, 0.3);
    var c = mix(vec3<f32>(0.957, 0.941, 0.906), vec3<f32>(0.914, 0.894, 0.851), clamp(dot(v, v) * 1.7, 0.0, 1.0));
    // Its fibres, and where it is a little thicker.
    c = c * (0.985 + 0.018 * noise(on_board * vec2<f32>(0.9, 0.35)) + 0.012 * noise(on_board * 0.013));
    let ink = vec3<f32>(0.290, 0.345, 0.520);
    if (its_own()) {
        c = mix(c, ink, 0.46 * dots(at, steady(32.0), 1.3));
    } else {
        c = patterned(c, at, vec4<f32>(ink, 0.30));
    }
    return rune_from_srgb(vec4<f32>(c + grain(in.pos.xy), 1.0));
}
"#;

/// A drawing on blue paper: fine squares, stronger ones, and a small cross where the strong lines meet.
const BLUEPRINT: &str = r#"
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let at = in.uv * u_rune.size - pan();
    let on_board = at / zoom();
    let v = in.uv - vec2<f32>(0.5, 0.35);
    var c = mix(vec3<f32>(0.082, 0.302, 0.522), vec3<f32>(0.035, 0.172, 0.340), clamp(dot(v, v) * 1.8, 0.0, 1.0));
    // The blue never came out quite even.
    c = c * (0.93 + 0.14 * noise(on_board * 0.0065) + 0.02 * noise(on_board * 0.5));
    let ink = vec3<f32>(0.800, 0.910, 1.0);
    if (its_own()) {
        let near = 20.0 * zoom();
        let wide = near * 8.0;
        c = mix(c, ink, 0.075 * smoothstep(7.0, 16.0, near) * lines(at, near, 0.4));
        c = mix(c, ink, 0.20 * smoothstep(10.0, 40.0, wide) * lines(at, wide, 0.5));
        let d = abs(fract(at / wide + 0.5) - 0.5) * wide;
        c = mix(c, ink, 0.55 * smoothstep(40.0, 90.0, wide) * step(max(d.x, d.y), 7.0) * lines(at, wide, 0.7));
    } else {
        c = patterned(c, at, vec4<f32>(ink, 0.30));
    }
    return rune_from_srgb(vec4<f32>(c + grain(in.pos.xy), 1.0));
}
"#;

/// A floor of six-sided clay tiles. Each came out of the oven a little different.
const KOPITIAM: &str = r#"
const SIDE: vec2<f32> = vec2<f32>(1.0, 1.7320508);
// From the middle of the tile, and which tile it is.
fn tile(p: vec2<f32>) -> vec4<f32> {
    let i = floor(vec4<f32>(p, p - vec2<f32>(0.5, 1.0)) / SIDE.xyxy) + 0.5;
    let a = p - i.xy * SIDE;
    let b = p - (i.zw + 0.5) * SIDE;
    if (dot(a, a) < dot(b, b)) { return vec4<f32>(a, i.xy); }
    return vec4<f32>(b, i.zw + 0.5);
}
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let at = in.uv * u_rune.size - pan();
    let on_board = at / zoom();
    let v = in.uv - vec2<f32>(0.5, 0.3);
    let dim = 1.0 - 0.42 * clamp(dot(v, v) * 1.7, 0.0, 1.0);
    let worn = noise(on_board * 0.05) * 0.5 + noise(on_board * 0.31) * 0.5;
    var c = vec3<f32>(0.462, 0.232, 0.160);
    if (its_own()) {
        let gap = 92.0 * zoom();
        let t = tile(at / gap);
        let seen = smoothstep(12.0, 34.0, gap);
        let turn = hash(t.zw * 2.0 + 17.0);
        let clay = mix(vec3<f32>(0.405, 0.190, 0.128), vec3<f32>(0.520, 0.275, 0.190), turn);
        // Now and then a dark one.
        let burnt = mix(clay, vec3<f32>(0.300, 0.150, 0.112), step(0.90, hash(t.zw * 3.0 + 5.0)));
        // Points to its edge, and a little light on the side towards the door.
        let edge = (0.5 - max(dot(abs(t.xy), SIDE * 0.5), abs(t.x))) * gap;
        let lit = smoothstep(4.5, 1.5, edge) * dot(normalize(t.xy + vec2<f32>(0.0001)), vec2<f32>(-0.45, -0.89));
        var made = burnt + vec3<f32>(0.10, 0.075, 0.055) * lit;
        made = mix(vec3<f32>(0.215, 0.110, 0.080), made, smoothstep(0.5, 1.7, edge));
        c = mix(c, made, seen);
    } else {
        c = patterned(c, at, vec4<f32>(0.985, 0.860, 0.700, 0.30));
    }
    c = c * dim * (0.92 + 0.16 * worn);
    return rune_from_srgb(vec4<f32>(c + grain(in.pos.xy), 1.0));
}
"#;

/// Black ground that has cracked, with green light under it.
const KRACKED: &str = r#"
fn stone(i: vec2<f32>) -> vec2<f32> { return vec2<f32>(hash(i + 3.7), hash(i * 1.31 + 11.9)); }
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let at = in.uv * u_rune.size - pan();
    let on_board = at / zoom();
    let v = in.uv - vec2<f32>(0.5, 0.25);
    var c = mix(vec3<f32>(0.040, 0.062, 0.046), vec3<f32>(0.018, 0.024, 0.019), clamp(dot(v, v) * 2.4, 0.0, 1.0));
    c = c * (0.86 + 0.28 * noise(on_board * 0.21));
    let green = vec3<f32>(0.361, 0.941, 0.541);
    if (its_own()) {
        let wide = 300.0;
        var p = on_board / wide;
        p = p + 0.16 * vec2<f32>(noise(p * 3.1) - 0.5, noise(p * 3.1 + 31.0) - 0.5) + 0.03 * noise(p * 13.0);
        let i = floor(p);
        // The two nearest stones: between them runs a crack.
        var near = 9.0;
        var next = 9.0;
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let j = i + vec2<f32>(f32(x), f32(y));
                let d = distance(p, j + 0.12 + 0.76 * stone(j));
                if (d < near) { next = near; near = d; } else if (d < next) { next = d; }
            }
        }
        let far = (next - near) * 0.5 * wide * zoom();
        // Some stay shut, and light comes out of the widest.
        let open = smoothstep(0.34, 0.74, noise(on_board * 0.0032 + 7.0));
        let seen = smoothstep(46.0, 120.0, wide * zoom());
        c = mix(c, vec3<f32>(0.0), 0.7 * seen * smoothstep(2.6, 0.8, far));
        c = c + green * seen * open * (0.42 * smoothstep(1.5, 0.3, far) + 0.10 * exp(-far / 9.0) + 0.045 * exp(-far / 34.0));
    } else {
        c = patterned(c, at, vec4<f32>(green, 0.20));
    }
    return rune_from_srgb(vec4<f32>(c + grain(in.pos.xy), 1.0));
}
"#;

const ALL: [&str; 8] = [PEGBOARD, LAMP, FIELDS, MAT, PAPER, BLUEPRINT, KOPITIAM, KRACKED];

/// The lamp trails the hand a little.
const SWING: Spring = Spring::new(0.45, 0.0);

fn shader(which: usize, camera: &Camera) -> ElementShader {
    thread_local! {
        static READY: [OnceCell<ShaderSpec>; 8] = const { [const { OnceCell::new() }; 8] };
    }
    let spec = READY.with(|r| {
        r[which].get_or_init(|| ShaderSpec::new(format!("{SHARED}{}", ALL[which]))).clone()
    });
    ElementShader::new(spec).live_vec2(&camera.pan).live_f32(&camera.zoom).live_vec2(camera.lamp.smooth(SWING))
        .live_f32(&looks::PATTERN.with(|p| p.clone()))
}

fn whole(key: &'static str) -> El {
    el().key(key).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden().inert()
}

/// What the board lies on.
pub fn ground(camera: &Camera) -> El {
    let which = match look() {
        Look::Lamp => 0,
        Look::Glass => 2,
        Look::Bench => 3,
        Look::Paper => 4,
        Look::Blueprint => 5,
        Look::Kopitiam => 6,
        Look::Kracked => 7,
    };
    whole("ground").fill(first()).shader(shader(which, camera))
}

/// Its colour in the moment before the graphics chip is ready, and in small pictures of a board.
pub fn first() -> Color {
    match look() {
        Look::Bench => Color::srgb(0x125A3F),
        Look::Paper => Color::srgb(0xF1EDE4),
        Look::Blueprint => Color::srgb(0x0F406F),
        Look::Kopitiam => Color::srgb(0x6B3526),
        Look::Lamp | Look::Glass | Look::Kracked => bg(),
    }
}

/// The lamp's light on everything that lies on the board.
pub fn lamp(camera: &Camera) -> Option<El> {
    // Nearly nothing to look at by itself: until the graphics chip is ready, it is drawn as it is.
    (look() == Look::Lamp).then(|| {
        whole("lamp").fill(Color::BLACK.alpha(0.004)).shader(shader(1, camera).hide_while_compiling())
    })
}

#[cfg(test)]
mod tests {
    use bengkel_kit::{chip_fill, shine, soft, soft_hover, theme::*};
    use bengkel_model::{Id, Item, What};
    use rune::Color;

    use crate::things::{label_color, made_of};

    /// What can lie behind a surface that lets some through: the brightest fields of the glass look.
    fn behind(look: Look) -> Vec<Color> {
        match look {
            Look::Glass => [0x07111E, 0x0B543D, 0x06404F, 0x332A75, 0x85374D].map(Color::srgb).into(),
            _ => vec![bg()],
        }
    }

    /// The same mixing as on the screen, in sRGB.
    fn over(top: Color, under: Color) -> Color {
        let coded = |l: f32| if l <= 0.0031308 { 12.92 * l } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
        let mix = |t: f32, u: f32| ((coded(t) * top.a + coded(u) * (1.0 - top.a)) * 255.0).round() as u8;
        Color::srgb_u8(mix(top.r, under.r), mix(top.g, under.g), mix(top.b, under.b))
    }

    /// The lamp straight above: it lights words as much as what they are on.
    fn lit(look: Look, color: Color) -> Color {
        if look == Look::Lamp { over(Color::srgb_u8(255, 219, 158).alpha(0.10), color) } else { color }
    }

    #[test]
    fn words_can_be_read_on_every_surface_in_every_look() {
        let mut short = Vec::new();
        let mut check = |look, word: &str, on: &str, color, surface| {
            let contrast = lit(look, color).contrast(lit(look, surface));
            if contrast < 4.5 {
                short.push(format!("{look:?}: {word} on {on} {contrast:.2}"));
            }
        };
        for look in Look::ALL {
            set_look(look);
            let plain = [("ink", ink()), ("ink_2", ink_2()), ("muted", muted())];
            let words = [("green", green()), ("amber", amber()), ("red", red()), ("blue", blue()), ("violet", violet()), ("pink", pink())];
            let ends = |c| shine().map_or(vec![c], |(top, bottom)| vec![over(top, c), over(bottom, c)]);
            for under in behind(look) {
                for (on, surface) in [("bg", bg()), ("panel", panel()), ("panel_2", panel_2()), ("raised", raised())] {
                    for made in ends(over(surface, under)) {
                        plain.iter().chain(&words).for_each(|(word, color)| check(look, word, on, *color, made));
                    }
                }
                for label in ["", "Idea", "To do", "Doing", "Waiting", "Done", "Mine"] {
                    let mut card = Item::card(Id::read("000000000000000a").unwrap(), [0.0; 2]);
                    card.what = What::Card { title: String::new(), text: String::new(), label: label.into() };
                    for made in ends(over(made_of(&card), under)) {
                        plain.iter().for_each(|(word, color)| check(look, word, label, *color, made));
                        let color = label_color(label);
                        check(look, "its label", label, color, over(chip_fill(color), made));
                    }
                }
            }
            for make in [Item::records, Item::timer, Item::countdown, Item::goal, Item::habits, Item::links] {
                let item = make(Id::read("000000000000000a").unwrap(), [0.0; 2]);
                let on = crate::state::kind_of(&item);
                for under in behind(look) {
                    for made in ends(over(made_of(&item), under)) {
                        for surface in [made, over(soft(), made), over(soft_hover(), made)] {
                            plain.iter().chain(&words).for_each(|(word, color)| check(look, word, on, *color, surface));
                        }
                        words.iter().for_each(|(word, color)| check(look, word, "its tile", *color, over(chip_fill(*color), made)));
                    }
                }
            }
            // What an empty board says is written on the ground itself.
            for color in dark(|| [ink(), ink_2()]) {
                check(look, "empty", "the ground", color, super::first());
            }
            // And so is what people write there, also in a frame.
            for ink in bengkel_model::Ink::ALL {
                for ground in [super::first(), over(dark(self::ink).alpha(0.05), super::first())] {
                    check(look, crate::draw::ink_name(*ink), "the ground", crate::drawn::on_ground(*ink), ground);
                }
                check(look, "words", "a shape", self::ink(), crate::drawn::filled(*ink));
            }
            check(look, "Add", "the main button", on_green(), green());
        }
        set_look(Look::Bench);
        assert!(short.is_empty(), "{} are hard to read: {short:#?}", short.len());
    }

    #[test]
    fn tools_are_dark_on_the_workbench_and_in_the_coffee_shop() {
        for look in Look::ALL {
            set_look(look);
            let thing = panel();
            let two = matches!(look, Look::Bench | Look::Kopitiam);
            assert_eq!(dark(panel) != thing, two, "{look:?}");
            assert!(!two || dark(panel).luminance() < 0.05 && thing.luminance() > 0.8);
            assert_eq!(panel(), thing);
            // Words on the bars, their buttons and their menus.
            for surface in dark(|| [panel(), panel_2(), raised()]).map(|c| if look == Look::Glass { solid(c) } else { c }) {
                for word in dark(|| [ink(), ink_2(), muted(), green(), amber(), red()]) {
                    assert!(word.contrast(surface) >= 4.5, "{look:?}: {word:?} on {surface:?}");
                }
            }
        }
        set_look(Look::Bench);
    }
}
