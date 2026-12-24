//! The generated application's operation registration.

use sc_command::{Built, OpError, Ops};
#[cfg(feature = "cron")]
use sc_command::{ErrorKind, Surfaces};
use serde_json::{Value, json};
use service::Stores;

#[cfg(feature = "cron")]
const fn surfaces() -> Surfaces {
    if crate::MCP_ENABLED {
        Surfaces::ALL
    } else {
        Surfaces::ALL.without_mcp()
    }
}

/// Registers each enabled operation once and returns the native HTTP and MCP routers.
///
/// # Errors
///
/// Returns an operation error if the registration names conflict.
pub fn build(
    stores: Stores,
    #[cfg(feature = "cron")] cron: Option<crate::cron::Scheduler>,
) -> Result<Built<crate::Server>, OpError> {
    registrations(
        Binding::Live(stores),
        #[cfg(feature = "cron")]
        cron.map(Binding::Live),
    )
}

/// Describes the enabled HTTP routes and MCP tools without opening stores.
///
/// # Errors
/// Returns an operation error if the registration names conflict.
pub fn describe() -> Result<(utoipa::openapi::OpenApi, Vec<Value>), OpError> {
    let built = registrations(
        Binding::Describe,
        #[cfg(feature = "cron")]
        Some(Binding::Describe),
    )?;
    let mut openapi = built.http.get_openapi().clone();
    openapi.merge(crate::routes::ready_openapi());
    openapi.merge(crate::routes::contract_openapi());
    let mut tools = built.tools.list_all();
    tools.sort_by(|left, right| left.name.cmp(&right.name));
    let tools = tools
        .into_iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.description,
                "inputSchema": tool.input_schema,
            })
        })
        .collect();
    Ok((openapi, tools))
}

#[derive(Clone)]
pub(crate) enum Binding<T> {
    Live(T),
    Describe,
}

#[cfg(feature = "cron")]
macro_rules! bind {
    ($binding:expr, $handler:expr) => {
        ({
            let binding = $binding.clone();
            move |request| {
                let binding = binding.clone();
                async move {
                    let Binding::Live(state) = binding else {
                        return Err(OpError::from_code(
                            ErrorKind::Internal,
                            "OPS.BINDING_MISSING",
                            "the operation was built for API description only",
                        ));
                    };
                    ($handler)(state, request).await
                }
            }
        })
    };
}

fn registrations(
    _stores: Binding<Stores>,
    #[cfg(feature = "cron")] cron: Option<Binding<crate::cron::Scheduler>>,
) -> Result<Built<crate::Server>, OpError> {
    let ops = Ops::new();
    #[cfg(feature = "cron")]
    if let Some(scheduler) = cron {
        register_cron(&mut ops, scheduler);
    }
    let built = ops.build()?;
    Ok(built)
}

#[cfg(feature = "cron")]
pub(crate) fn register_cron(
    ops: &mut Ops<crate::Server>,
    scheduler: Binding<crate::cron::Scheduler>,
) {
    use crate::cron;
    use api_types::{CRON_ADD, CRON_DISABLE, CRON_ENABLE, CRON_LIST, CRON_REMOVE, CRON_TRIGGER};

    ops.add(CRON_ADD, surfaces(), bind!(scheduler, cron::add))
        .add(CRON_LIST, surfaces(), bind!(scheduler, cron::list))
        .add(CRON_REMOVE, surfaces(), bind!(scheduler, cron::remove))
        .add(CRON_ENABLE, surfaces(), bind!(scheduler, cron::enable))
        .add(CRON_DISABLE, surfaces(), bind!(scheduler, cron::disable))
        .add(CRON_TRIGGER, surfaces(), bind!(scheduler, cron::trigger));
}

#[cfg(test)]
mod tests {
    #[test]
    fn ops_build_succeeds() {
        super::describe().expect("all enabled operations register together");
    }
}
