use std::{collections::HashMap, io::Write, str};

use chrono::{DateTime, Utc};
use git2::{Commit, Odb, Oid};

use super::{CommitEdit, Error};

pub(super) struct RewrittenCommit {
    pub(super) bytes: Vec<u8>,
    pub(super) signature_removed: bool,
}

pub(super) fn rewrite(
    commit: &Commit<'_>,
    odb: &Odb<'_>,
    mut edit: Option<CommitEdit>,
    replacements: &HashMap<Oid, Oid>,
) -> Result<Option<RewrittenCommit>, Error> {
    let parent_changed = commit.parent_ids().any(|id| replacements.contains_key(&id));
    if edit.is_none() && !parent_changed {
        return Ok(None);
    }
    if let Some(edit) = &mut edit
        && edit.dates.is_some_and(|dates| {
            dates.author.timestamp() == commit.author().when().seconds()
                && dates.committer.timestamp() == commit.time().seconds()
        })
    {
        edit.dates = None;
    }

    let object = odb.read(commit.id())?;
    let original_bytes = object.data();
    let separator = original_bytes
        .windows(2)
        .position(|bytes| bytes == b"\n\n")
        .ok_or(Error::MalformedCommit(
            "Commit headers are missing a message separator.",
        ))?;
    let (headers, original_message) = original_bytes.split_at(separator + 2);
    let (mut replacement_message, dates) =
        edit.map_or((None, None), |edit| (edit.message, edit.dates));
    if let Some(message) = &mut replacement_message
        && !message.ends_with('\n')
    {
        message.push('\n');
    }
    let message = replacement_message
        .as_deref()
        .map_or(original_message, str::as_bytes);
    let message_changed = message != original_message;
    if !parent_changed && !message_changed && dates.is_none() {
        return Ok(None);
    }
    let mut buffer = Vec::with_capacity(original_bytes.len());
    let mut signature_removed = false;

    // Copy untouched headers and messages byte for byte, including legacy encodings.
    let mut headers = headers.split_inclusive(|&byte| byte == b'\n').peekable();
    while let Some(line) = headers.next() {
        if line.starts_with(b"gpgsig ")
            || line.starts_with(b"gpgsig-sha256 ")
            || find_replacement_parent(line, b"mergetag object ", replacements)?.is_some()
        {
            signature_removed = true;
            while headers.next_if(|line| line.starts_with(b" ")).is_some() {}
            continue;
        }

        if let Some(parent_oid) = find_replacement_parent(line, b"parent ", replacements)? {
            writeln!(&mut buffer, "parent {parent_oid}").expect("writing to a Vec cannot fail");
        } else if let Some(dates) = dates
            && (line.starts_with(b"author ") || line.starts_with(b"committer "))
        {
            let date = if line.starts_with(b"author ") {
                dates.author
            } else {
                dates.committer
            };
            write_identity_date(&mut buffer, line, date)?;
        } else if !(line.starts_with(b"encoding ") && message_changed) {
            buffer.extend_from_slice(line);
        }
    }

    buffer.extend_from_slice(message);
    Ok(Some(RewrittenCommit {
        bytes: buffer,
        signature_removed,
    }))
}

fn find_replacement_parent(
    line: &[u8],
    prefix: &[u8],
    replacements: &HashMap<Oid, Oid>,
) -> Result<Option<Oid>, Error> {
    let Some(parent_bytes) = line.strip_prefix(prefix) else {
        return Ok(None);
    };
    let parent_text =
        str::from_utf8(parent_bytes.trim_ascii_end()).map_err(Error::InvalidParentId)?;
    let parent_oid = Oid::from_str(parent_text)?;
    Ok(replacements.get(&parent_oid).copied())
}

fn write_identity_date(
    buffer: &mut Vec<u8>,
    line: &[u8],
    date: DateTime<Utc>,
) -> Result<(), Error> {
    let mut spaces = line
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(index, &byte)| (byte == b' ').then_some(index));
    let (offset_start, timestamp_separator) =
        spaces
            .next()
            .zip(spaces.next())
            .ok_or(Error::MalformedCommit(
                "Invalid author or committer timestamp.",
            ))?;
    buffer.extend_from_slice(&line[..=timestamp_separator]);
    buffer.extend_from_slice(date.timestamp().to_string().as_bytes());
    buffer.extend_from_slice(&line[offset_start..]);
    Ok(())
}
