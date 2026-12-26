//! The speed beside the icon in the menu bar, in two small lines. NSH shows a square icon and one line of
//! text in the menu bar's size there, which takes three times the room, so the icon is drawn here with the
//! speed in it. The app gives NSH one icon and never another, or NSH would put that in the place of this.

use block2::RcBlock;
use core_lib::tr;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{AnyThread, MainThreadMarker, Message};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSFont, NSFontAttributeName, NSFontWeightMedium, NSImage, NSStatusBarButton,
    NSStringDrawing, NSView,
};
use objc2_foundation::{NSData, NSDictionary, NSPoint, NSRect, NSSize, NSString};

/// Of a kernel that runs, and of one that does not, which is NSH's too.
const ICON: &[u8] = include_bytes!("../../../tray.svg");
const ICON_OFF: &[u8] = include_bytes!("../../../tray-off.svg");
/// The size NSH shows an icon at.
const SIDE: f64 = 18.0;
const GAP: f64 = 3.0;
const FONT_SIZE: f64 = 9.0;
/// Where the lines start from the bottom, the upper one first.
const LINES: [f64; 2] = [SIDE / 2.0 - 1.0, -1.0];
/// As wide as any line, so that the items beside this one do not move.
const WIDEST: &str = "↑888K";

/// Shows the icon with the upload over the download beside it, or alone. On the main thread only.
pub fn show(is_running: bool, speed: Option<[String; 2]>) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let windows = NSApplication::sharedApplication(mtm).windows();
    if let Some(button) = windows.iter().find_map(|w| button_in(&*w.contentView()?)) {
        let told =
            speed.as_ref().map(|[up, down]| NSString::from_str(&tr!("上传 {up}，下载 {down}", "{up} up, {down} down")));
        let lines = speed.map(|[up, down]| [format!("↑{up}"), format!("↓{down}")]);
        button.setImage(Some(&draw(if is_running { ICON } else { ICON_OFF }, lines)));
        // A picture says nothing to VoiceOver. The name of the button is NSH's.
        // SAFETY: a string is what a button's value may be.
        unsafe { button.setAccessibilityValue(told.as_deref().map(|t| t.as_ref())) };
    }
}

/// The one of our item in the menu bar, which NSH keeps to itself.
fn button_in(view: &NSView) -> Option<Retained<NSStatusBarButton>> {
    let own = view.retain().downcast::<NSStatusBarButton>().ok();
    own.or_else(|| view.subviews().iter().find_map(|v| button_in(&v)))
}

fn draw(icon: &[u8], lines: Option<[String; 2]>) -> Retained<NSImage> {
    let icon = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(icon));
    // SAFETY: constants of AppKit's.
    let (weight, key) = unsafe { (NSFontWeightMedium, NSFontAttributeName) };
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(FONT_SIZE, weight);
    let style: Retained<NSDictionary<NSString, AnyObject>> =
        NSDictionary::from_slices(&[key], &[font.as_ref() as &AnyObject]);
    // SAFETY: the key goes with a font, here and below.
    let text = || unsafe { NSString::from_str(WIDEST).sizeWithAttributes(Some(&style)) }.width.ceil();
    let width = if lines.is_some() { SIDE + GAP + text() } else { SIDE };
    let handler = RcBlock::new(move |_: NSRect| {
        if let Some(icon) = &icon {
            icon.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(SIDE, SIDE)));
        }
        for (line, y) in lines.iter().flatten().zip(LINES) {
            let at = NSPoint::new(SIDE + GAP, y);
            unsafe { NSString::from_str(line).drawAtPoint_withAttributes(at, Some(&style)) };
        }
        Bool::YES
    });
    // Drawn anew for each display, sharp on all of them.
    let image = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(width, SIDE), false, &handler);
    // In the color of the menu bar's text.
    image.setTemplate(true);
    image
}
