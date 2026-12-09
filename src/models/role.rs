use laravel::prelude::*;
use serde::{Deserialize, Serialize};

/// Membership roles, declared lowest to highest so `Ord` ranks them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Viewer,
    Editor,
    Admin,
    Owner,
}

/// What a member below admin may do in one section of a workspace. Admins and owners always have full access.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SectionAccess {
    None,
    View,
    Edit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Diagrams,
    Drawings,
}
