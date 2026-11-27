slint::include_modules!();

use nexusflow_core::{
    run_workflow, Language, NodeData, WorkflowEdge, WorkflowNode, WorkflowRequest,
};

fn format_f64_literal(raw: &str) -> Result<(f64, String), String> {
    let trimmed = raw.trim();
    let value = trimmed
        .parse::<f64>()
        .map_err(|_| format!("Invalid float value: '{trimmed}'"))?;

    if !value.is_finite() || value < 0.0 {
        return Err("Duration must be a finite non-negative number".into());
    }

    Ok((value, format!("{value:?}")))
}

fn delay_workflow(seconds: f64) -> WorkflowRequest {
    WorkflowRequest {
        language: Language::Rust,
        nodes: vec![WorkflowNode {
            id: "delay-1".into(),
            kind: "delayNode".into(),
            data: NodeData {
                label: "Sleep".into(),
                code: String::new(),
                seconds,
                variable_name: String::new(),
                value: String::new(),
                condition_value: String::new(),
                operator: "equals".into(),
                then_code: String::new(),
                else_code: String::new(),
                start: 0,
                end: 3,
                body_code: String::new(),
                path: String::new(),
                content: String::new(),
                append: false,
                title: String::new(),
                message: String::new(),
                executable: String::new(),
                args: Vec::new(),
            },
        }],
        edges: Vec::<WorkflowEdge>::new(),
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let ui_weak = ui.as_weak();

    ui.on_run_workflow(move |input| {
        let (seconds, literal) = match format_f64_literal(input.as_str()) {
            Ok(value) => value,
            Err(error) => {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_status_text(format!("Error: {error}").into());
                }
                return;
            }
        };

        let Some(ui) = ui_weak.upgrade() else {
            return;
        };
        if ui.get_running() {
            return;
        }

        ui.set_running(true);
        ui.set_status_text("Preparing workflow...".into());
        let ui_weak = ui.as_weak();

        std::thread::spawn(move || {
            let result = run_workflow(delay_workflow(seconds)).map(|result| {
                format!(
                    "Launched {seconds}s delay -> generated: std::thread::sleep(std::time::Duration::from_secs_f64({literal}));\n{}\nWorkspace: {}",
                    result.message, result.workspace
                )
            });
            let status = result.unwrap_or_else(|error| format!("Error: {error}"));

            if let Err(error) = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_status_text(status.into());
                    ui.set_running(false);
                }
            }) {
                eprintln!("Could not update the workflow status: {error}");
            }
        });
    });

    ui.run()
}

#[cfg(test)]
mod tests {
    use super::format_f64_literal;

    #[test]
    fn normalizes_integer_and_exponent_float_literals() {
        assert_eq!(format_f64_literal("1").unwrap(), (1.0, "1.0".into()));
        assert_eq!(format_f64_literal("1e-3").unwrap(), (0.001, "0.001".into()));
    }

    #[test]
    fn rejects_invalid_and_non_finite_durations() {
        assert!(format_f64_literal("not a number").is_err());
        assert!(format_f64_literal("NaN").is_err());
        assert!(format_f64_literal("-1").is_err());
    }
}
