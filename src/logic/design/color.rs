#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn parse(text: &str) -> Option<Rgb> {
        let hex = text.trim().strip_prefix('#').unwrap_or(text.trim());
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let part = |from: usize| u8::from_str_radix(&hex[from..from + 2], 16).ok();
        Some(Rgb(part(0)?, part(2)?, part(4)?))
    }

    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    pub fn is_light(self) -> bool {
        0.299 * f32::from(self.0) + 0.587 * f32::from(self.1) + 0.114 * f32::from(self.2) > 140.0
    }

    pub fn mix(self, other: Rgb, share: f32) -> Rgb {
        let blend = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * share).round() as u8;
        Rgb(blend(self.0, other.0), blend(self.1, other.1), blend(self.2, other.2))
    }

    pub fn shift(self, delta: f32) -> Rgb {
        let (hue, saturation, lightness) = self.hsl();
        from_hsl(hue, saturation, (lightness + delta).clamp(0.0, 1.0))
    }

    pub fn lightness(self) -> f32 {
        self.hsl().2
    }

    pub fn hsv(self) -> (f32, f32, f32) {
        let (max, min) = self.bounds();
        (self.hue(), if max > 0.0 { (max - min) / max } else { 0.0 }, max)
    }

    pub fn from_hsv(hue: f32, saturation: f32, value: f32) -> Rgb {
        let lightness = value * (1.0 - saturation / 2.0);
        let room = lightness.min(1.0 - lightness);
        from_hsl(hue, if room > 0.0 { (value - lightness) / room } else { 0.0 }, lightness)
    }

    fn hsl(self) -> (f32, f32, f32) {
        let (max, min) = self.bounds();
        let lightness = (max + min) / 2.0;
        let room = 1.0 - (2.0 * lightness - 1.0).abs();
        (self.hue(), if room > 0.0 { (max - min) / room } else { 0.0 }, lightness)
    }

    fn hue(self) -> f32 {
        let (r, g, b) = self.floats();
        let (max, min) = self.bounds();
        let range = max - min;
        if range <= 0.0 {
            return 0.0;
        }
        let sector = if max == r {
            ((g - b) / range).rem_euclid(6.0)
        } else if max == g {
            (b - r) / range + 2.0
        } else {
            (r - g) / range + 4.0
        };
        sector * 60.0
    }

    fn bounds(self) -> (f32, f32) {
        let (r, g, b) = self.floats();
        (r.max(g).max(b), r.min(g).min(b))
    }

    fn floats(self) -> (f32, f32, f32) {
        (f32::from(self.0) / 255.0, f32::from(self.1) / 255.0, f32::from(self.2) / 255.0)
    }
}

fn from_hsl(hue: f32, saturation: f32, lightness: f32) -> Rgb {
    let spread = saturation.clamp(0.0, 1.0) * lightness.min(1.0 - lightness);
    let channel = |offset: f32| {
        let k = (offset + hue / 30.0).rem_euclid(12.0);
        let value = lightness - spread * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (value * 255.0).round().clamp(0.0, 255.0) as u8
    };
    Rgb(channel(0.0), channel(8.0), channel(4.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_hex() {
        assert_eq!(Rgb::parse("#88C0d0"), Some(Rgb(0x88, 0xc0, 0xd0)));
        assert_eq!(Rgb::parse(" 14171f "), Some(Rgb(0x14, 0x17, 0x1f)));
        assert_eq!(Rgb::parse("#fff"), None);
        assert_eq!(Rgb::parse("#zzzzzz"), None);
        assert_eq!(Rgb::parse("äöü"), None);
        assert_eq!(Rgb(1, 2, 255).hex(), "#0102ff");
    }

    #[test]
    fn color_survives_the_way_through_hsv() {
        for color in [Rgb(0, 0, 0), Rgb(255, 255, 255), Rgb(0xfc, 0xee, 0x0a), Rgb(0x88, 0xc0, 0xd0), Rgb(0xff, 0x2a, 0x6d)] {
            let (hue, saturation, value) = color.hsv();
            assert_eq!(Rgb::from_hsv(hue, saturation, value), color);
            assert_eq!(color.shift(0.0), color);
        }
    }
}
