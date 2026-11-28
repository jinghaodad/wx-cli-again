use anyhow::Result;

use super::output::{print_response, OutputOpts};
use super::transport;
use crate::ipc::Request;

pub fn cmd_emoticons(limit: usize, opts: OutputOpts) -> Result<()> {
    let response = transport::send(Request::Emoticons { limit })?;
    print_response(&response.data, &opts)
}
