// SPDX-License-Identifier: GPL-3.0-or-later

macro_rules! ipc_commands {
    ($consumer:ident) => {
        $consumer!(
            get_backend_info,
            get_settings,
            update_settings,
            discover_inputs,
            plan_export,
            start_export,
            list_jobs,
            get_job,
            resolve_confirmation,
            cancel_job,
            get_result_details,
            browse_directory,
            open_output_directory,
            get_storage_usage,
            clean_storage,
            get_about
        );
    };
}
