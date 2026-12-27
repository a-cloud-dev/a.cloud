use crate::{
    error::{Error, Result},
    limits::Limits,
    values,
};

use super::{Admitted, Call, Runtime, incompatible};

impl Runtime {
    pub(super) fn crossing(&self, value_bytes: Option<usize>) -> Limits {
        Limits {
            max_value_bytes: value_bytes.unwrap_or(self.core.limits.max_value_bytes),
            ..self.core.limits.clone()
        }
    }

    pub(super) fn accept(
        &self,
        admitted: &Admitted,
        call: &Call,
        block: Option<&[u8]>,
        value_bytes: Option<usize>,
    ) -> Result<()> {
        let member = admitted
            .data
            .members
            .get(&call.plugin)
            .ok_or_else(|| Error::Unavailable(format!("{} is not active", call.plugin)))?;
        let signature = member
            .loaded
            .shape
            .export(&call.interface)
            .and_then(|found| found.functions.get(&call.function))
            .ok_or_else(|| incompatible("function is not exported"))?;
        if signature.params.len() != call.args.len() {
            return Err(incompatible("argument count differs"));
        }
        let limits = self.crossing(value_bytes);
        let beside = block.map_or(0, <[u8]>::len);
        values::check_with(&call.args, beside, &limits)?;
        Ok(())
    }
}
