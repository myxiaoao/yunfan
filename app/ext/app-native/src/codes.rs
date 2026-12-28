//! Reads QR codes with what macOS has for that, and finds what they are made of.

use crate::subscriptions;
use anyhow::{Context, anyhow, bail};
use core_lib::share::{self, Found};
use core_lib::{config, tr};
use objc2::AnyThread;
use objc2::rc::autoreleasepool;
use objc2_foundation::{NSArray, NSData, NSDictionary};
use objc2_vision::{VNBarcodeSymbologyQR, VNDetectBarcodesRequest, VNImageRequestHandler, VNRequest};
use std::path::Path;

/// Larger than any screenshot.
const MAX_SIZE: u64 = 50 * 1024 * 1024;

pub fn read_file(path: &Path) -> anyhow::Result<Found> {
    let could_not = || tr!("无法读取文件", "Could not read the file");
    if std::fs::metadata(path).with_context(could_not)?.len() > MAX_SIZE {
        bail!(tr!("图片太大", "The picture is too large"));
    }
    read(&std::fs::read(path).with_context(could_not)?)
}

pub fn read(picture: &[u8]) -> anyhow::Result<Found> {
    share::read(&texts(picture)?)
}

/// What the QR codes in a picture say.
fn texts(picture: &[u8]) -> anyhow::Result<Vec<String>> {
    // Not on the main thread, where nobody else would let go of what this makes.
    autoreleasepool(|_| {
        let data = NSData::with_bytes(picture);
        let handler =
            VNImageRequestHandler::initWithData_options(VNImageRequestHandler::alloc(), &data, &NSDictionary::new());
        // SAFETY: these take no pointers, and the symbology is a constant of the framework.
        let request = unsafe { VNDetectBarcodesRequest::new() };
        if let Some(qr) = unsafe { VNBarcodeSymbologyQR } {
            unsafe { request.setSymbologies(&NSArray::from_slice(&[qr])) };
        }
        let all: &VNRequest = &request;
        handler
            .performRequests_error(&NSArray::from_slice(&[all]))
            .map_err(|_| anyhow!(tr!("无法识别这个文件，请选择图片", "This is no picture that can be read")))?;
        let found = unsafe { request.results() };
        let text = |code: objc2::rc::Retained<objc2_vision::VNBarcodeObservation>| unsafe { code.payloadStringValue() };
        Ok(found.into_iter().flat_map(|all| all.to_vec()).filter_map(text).map(|t| t.to_string()).collect())
    })
}

pub fn link_of_node(dir: &Path, tag: &str) -> anyhow::Result<String> {
    let subscriptions = subscriptions::load(dir)?;
    let node = subscriptions.iter().find_map(|s| {
        let at = config::tags(s).iter().position(|t| t.as_deref() == Some(tag))?;
        s.nodes.get(at)
    });
    share::link(node.context(tr!("节点已变化，请重试", "The nodes have changed. Try again"))?)
}

pub fn link_of_subscription(dir: &Path, id: &str) -> anyhow::Result<String> {
    let found = subscriptions::load(dir)?.into_iter().find(|s| s.id == id && !s.is_manual());
    Ok(found.context(tr!("没有这个订阅", "There is no such subscription"))?.url)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bitmap of a code, four dots to a module.
    fn bitmap(text: &str) -> Vec<u8> {
        let code = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).unwrap();
        let size = (code.size() + 8) * 4;
        let dots = (0..size).rev().flat_map(|y| (0..size).map(move |x| (x, y)));
        let shade = |(x, y): (i32, i32)| if code.get_module(x / 4 - 4, y / 4 - 4) { 0 } else { 255 };
        let mut file = b"BM".to_vec();
        for word in [54 + size * size * 4, 0, 54, 40, size, size, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
            file.extend(word.to_le_bytes());
        }
        file.extend(dots.map(shade).flat_map(|s| [s, s, s, 255]));
        file
    }

    #[test]
    fn reads_the_code_in_a_picture() {
        let link = "trojan://p%40@a.example:443?sni=s.example#%E9%A6%99%E6%B8%AF%2001";
        assert_eq!(read(&bitmap(link)).unwrap().links, link);
        assert!(read(&bitmap("hello")).is_err());
        assert!(read(b"no picture").is_err() && read(b"").is_err());
    }

    /// Another one would give away the password of a node the user did not choose.
    #[test]
    fn links_the_node_that_was_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let text = "ssr://x\ntrojan://first@a.example:1#Tokyo\ntrojan://second@a.example:2#Tokyo";
        let subscription = subscriptions::change(dir.path(), |store| {
            let new = store.add("S", "https://s.example/")?;
            new.nodes = core_lib::parse::parse(text)?;
            Ok(new.clone())
        });
        let tags = config::tags(&subscription.unwrap());
        assert_eq!((tags.len(), &tags[0]), (3, &None));
        for (tag, password) in tags[1..].iter().zip(["first", "second"]) {
            let link = link_of_node(dir.path(), tag.as_deref().unwrap()).unwrap();
            assert!(link.starts_with(&format!("trojan://{password}@")), "{link}");
        }
        assert!(link_of_node(dir.path(), "S / Osaka").is_err());
    }
}
