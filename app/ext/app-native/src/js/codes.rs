//! QR codes, which take nodes and subscriptions from one device to another.

use super::{attempt, in_dir};
use crate::codes;
use nsh_core::prelude::*;
use std::path::Path;

/// What there is in the QR codes of a picture.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Found {
    /// The address of a subscription, or `null` for nodes.
    pub url: Option<String>,
    /// What the subscription is called there, or empty.
    pub name: String,
    /// The share links of nodes, one to a line.
    pub links: String,
}

/// A QR code, and what it says.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Code {
    /// The picture, for the `src` of an image.
    pub image: String,
    /// A secret: with it anybody can use the node or the subscription.
    pub link: String,
}

/// QR codes of nodes and subscriptions.
#[module]
pub struct Codes;

#[module]
impl Codes {
    /// Reads those in a picture, as one that was pasted. Nothing is added.
    pub async fn read(picture: Vec<u8>) -> Result<Found, String> {
        attempt(move || codes::read(&picture)).await.map(found)
    }

    /// Reads those in the picture of a file.
    pub async fn read_file(path: String) -> Result<Found, String> {
        attempt(move || codes::read_file(Path::new(&path))).await.map(found)
    }

    /// What a page asks the app to add with a link. Nothing is added.
    pub fn asked(link: String) -> Result<Found, String> {
        core_lib::share::asked(&link).map(found).map_err(|e| format!("{e:#}"))
    }

    /// The one of a node, by its name among the members of the groups.
    pub async fn of_node(name: String) -> Result<Code, String> {
        in_dir(move |dir| code(codes::link_of_node(dir, &name)?)).await
    }

    /// The one of a subscription's address.
    pub async fn of_subscription(id: String) -> Result<Code, String> {
        in_dir(move |dir| code(codes::link_of_subscription(dir, &id)?)).await
    }
}

fn code(link: String) -> anyhow::Result<Code> {
    Ok(Code { image: core_lib::share::picture(&link)?, link })
}

fn found(found: core_lib::share::Found) -> Found {
    Found { url: found.url, name: found.name, links: found.links }
}
