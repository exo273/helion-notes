use super::*;
use gtk::subclass::prelude::ObjectSubclassIsExt;
use serde::{Deserialize, Serialize};

// Fractions of the available overflow, independent of the viewing aspect ratio.
// Zero offsets give existing documents the old centered crop.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Crop {
    x: i16,
    y: i16,
    zoom: u8,
}
impl Crop {
    fn focus(self) -> (f64, f64) {
        let unit = |v: i16| 0.5 + f64::from(v.clamp(-500, 500)) / 1000.;
        (unit(self.x), unit(self.y))
    }
    fn scale(self) -> f64 {
        1. + f64::from(self.zoom.min(150)) / 100.
    }
    fn size(self, w: f64, h: f64, iw: f64, ih: f64) -> (f64, f64) {
        let scale = (w / iw).max(h / ih) * self.scale();
        (iw * scale, ih * scale)
    }
    fn moved(self, dx: f64, dy: f64, extra_x: f64, extra_y: f64) -> Self {
        let shift = |v: i16, d: f64, extra: f64| {
            if extra < 1. {
                v
            } else {
                (v as f64 - d * 1000. / extra).round().clamp(-500., 500.) as i16
            }
        };
        Self {
            x: shift(self.x, dx, extra_x),
            y: shift(self.y, dy, extra_y),
            ..self
        }
    }
    #[cfg(debug_assertions)]
    pub fn example() -> Self {
        Self {
            x: -230,
            y: 120,
            zoom: 55,
        }
    }
    pub fn print_style(self) -> String {
        let (x, y) = self.focus();
        let point = format!("{:.1}% {:.1}%", x * 100., y * 100.);
        format!(
            "object-position:{point};transform-origin:{point};transform:scale({})",
            self.scale()
        )
    }
}
mod imp {
    use super::*;
    use gtk::subclass::prelude::*;
    #[derive(Default)]
    pub struct Cover {
        pub image: RefCell<Option<gdk::Texture>>,
        pub crop: Cell<Crop>,
    }
    #[glib::object_subclass]
    impl ObjectSubclass for Cover {
        const NAME: &'static str = "NivaCover";
        type Type = super::Cover;
        type ParentType = gtk::Widget;
    }
    impl ObjectImpl for Cover {}
    impl WidgetImpl for Cover {
        fn snapshot(&self, s: &gtk::Snapshot) {
            let obj = self.obj();
            let image = self.image.borrow();
            let Some(tex) = image.as_ref() else { return };
            let (w, h) = (obj.width() as f64, obj.height() as f64);
            let crop = self.crop.get();
            let (x, y) = crop.focus();
            let (tw, th) = crop.size(w, h, tex.width() as f64, tex.height() as f64);
            s.append_texture(
                tex,
                &gtk::graphene::Rect::new(
                    ((w - tw) * x) as f32,
                    ((h - th) * y) as f32,
                    tw as f32,
                    th as f32,
                ),
            );
        }
    }
}
glib::wrapper! {
    pub struct Cover(ObjectSubclass<imp::Cover>) @extends gtk::Widget,@implements gtk::Accessible,gtk::Buildable,gtk::ConstraintTarget;
}
impl Cover {
    pub fn new(p: &Page) -> Self {
        let w: Self = glib::Object::new();
        w.set_overflow(gtk::Overflow::Hidden);
        w.load(p);
        w
    }
    pub fn load(&self, p: &Page) {
        self.imp().image.replace(Some(library::art(p)));
        self.update(p.crop);
    }
    pub fn update(&self, crop: Crop) {
        self.imp().crop.set(crop);
        self.queue_draw();
    }
}
