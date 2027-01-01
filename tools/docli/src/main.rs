use docli::schema::CliModel;
use serde_json::json;

fn model(command: &clap::Command) -> Result<CliModel, serde_json::Error> {
    let mut model = docli::clap_model::from_clap(command);
    // Include Clap-generated help and version entries the adapter omits.
    for arg in command.get_arguments() {
        if matches!(
            arg.get_action(),
            clap::ArgAction::Help | clap::ArgAction::Version
        ) {
            let name = arg.get_id().as_str();
            if !model.options.iter().any(|option| option.name == name) {
                model.options.push(serde_json::from_value(json!({
                    "name": name,
                    "short": arg.get_short().map(|short| format!("-{short}")),
                    "long": arg.get_long().map(|long| format!("--{long}")),
                    "help": arg.get_help().map(ToString::to_string).unwrap_or_default(),
                }))?);
            }
        }
    }
    model.subcommands = command
        .get_subcommands()
        .filter(|child| !child.is_hide_set())
        .map(self::model)
        .collect::<Result<_, _>>()?;
    Ok(model)
}

fn main() -> Result<(), serde_json::Error> {
    let mut command = trus_cli::command();
    command.build();
    serde_json::to_writer(std::io::stdout().lock(), &model(&command)?)
}
