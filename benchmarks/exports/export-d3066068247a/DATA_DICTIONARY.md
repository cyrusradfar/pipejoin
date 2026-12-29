# Benchmark Suite Export Data Dictionary

Data dictionary version `dictionary_v1`. Generated from the same schema constants as the export CSV headers. Units, allowed values, null/skip semantics, ranking, precision, guardrails, and the chart map are listed below.

## Files and columns

### `observations.csv`

Rows: 3472 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `run_id` | number | identifier | — | Measured run identifier (empty for pure census lanes). |
| `host_id` | number | identifier | — | Host identifier (empty for pure census lanes). |
| `host_label` | string | — | — | observations.csv column host_label; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `is_primary_host` | integer | count | — | observations.csv column is_primary_host; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `host_headline_eligible` | integer | count | — | observations.csv column host_headline_eligible; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `segment` | string | — | search_extraction|analysis_aggregation|coding_tasks|fallback|self_test | observations.csv column segment; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `case_id` | number | identifier | — | observations.csv column case_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `case_label` | string | — | — | observations.csv column case_label; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `pipeline_display` | string | — | — | observations.csv column pipeline_display; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `corpus_id` | number | identifier | — | observations.csv column corpus_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `license` | string | — | — | observations.csv column license; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `attribution` | string | — | — | observations.csv column attribution; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `provenance` | string | — | — | observations.csv column provenance; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `slice_id` | number | identifier | — | observations.csv column slice_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `slice_label` | string | — | — | observations.csv column slice_label; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `slice_order` | string | — | — | observations.csv column slice_order; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `slice_bytes` | integer | count | — | observations.csv column slice_bytes; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `jit_cache_mode` | string | — | none|warm|cold | observations.csv column jit_cache_mode; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `arm` | string | — | shell|pj_serial|pj_j4|pj_default|pj_sh | observations.csv column arm; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `arm_label` | string | — | — | observations.csv column arm_label; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `jobs` | integer | count | — | observations.csv column jobs; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `metric` | string | — | — | Observation metric name; blank only for skipped/failed coverage rows. |
| `statistic` | string | — | — | observations.csv column statistic; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `value` | number | — | — | Median estimate; blank for skipped/failed or zero-denominator ratios. |
| `unit` | string | — | — | observations.csv column unit; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `mad` | number | — | — | observations.csv column mad; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `n` | integer | count | — | observations.csv column n; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `ci_low` | number | — | — | 95% paired percentile bootstrap interval bound when defined; blank for absolute times or zero denominator. |
| `ci_high` | number | — | — | 95% paired percentile bootstrap interval bound when defined; blank for absolute times or zero denominator. |
| `baseline_value` | number | — | — | Shell baseline median for paired rows; blank for absolute times. |
| `evidence_class` | string | — | measured|modeled|observed | observations.csv column evidence_class; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `outcome` | string | — | faster|inconclusive|regression|baseline|not_applicable | observations.csv column outcome; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `case_class` | string | — | headline|fallback|self_test | observations.csv column case_class; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `headline_eligible` | integer | count | — | observations.csv column headline_eligible; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `exclusion_reason` | string | — | — | observations.csv column exclusion_reason; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `flags` | string | — | — | Semicolon-separated flags (for example zero_denominator, zero_cpu_baseline, forced_jit_fallback); blank value/CI means no claim. |
| `plan_tier` | string | — | — | observations.csv column plan_tier; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `plan_parallel` | string | — | — | observations.csv column plan_parallel; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `plan_serial_reason` | string | — | — | observations.csv column plan_serial_reason; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `plan_opaque` | string | — | — | observations.csv column plan_opaque; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `plan_boundaries` | string | — | — | observations.csv column plan_boundaries; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `status` | string | — | ok|skipped|failed|present|missing | observations.csv column status; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `skip_reason` | string | — | — | observations.csv column skip_reason; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `notes` | string | — | — | observations.csv column notes; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |

### `samples.csv`

Rows: 3724 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `run_id` | number | identifier | — | Measured run identifier (empty for pure census lanes). |
| `host_id` | number | identifier | — | Host identifier (empty for pure census lanes). |
| `case_id` | number | identifier | — | samples.csv column case_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `segment` | string | — | search_extraction|analysis_aggregation|coding_tasks|fallback|self_test | samples.csv column segment; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `slice_id` | number | identifier | — | samples.csv column slice_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `slice_bytes` | integer | count | — | samples.csv column slice_bytes; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `jit_cache_mode` | string | — | none|warm|cold | samples.csv column jit_cache_mode; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `arm` | string | — | shell|pj_serial|pj_j4|pj_default|pj_sh | samples.csv column arm; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `round` | integer | count | — | samples.csv column round; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `round_order` | integer | count | — | samples.csv column round_order; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `shell_wall_ms` | number | ms | — | samples.csv column shell_wall_ms; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `arm_wall_ms` | number | ms | — | samples.csv column arm_wall_ms; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `wall_ratio` | number | ratio | — | samples.csv column wall_ratio; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `shell_cpu_ms` | number | ms | — | samples.csv column shell_cpu_ms; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `arm_cpu_ms` | number | ms | — | samples.csv column arm_cpu_ms; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `cpu_ratio` | number | ratio | — | samples.csv column cpu_ratio; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `parity_ok` | integer | count | — | samples.csv column parity_ok; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `output_bytes` | integer | count | — | samples.csv column output_bytes; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `exit_code` | integer | count | — | samples.csv column exit_code; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `case_class` | string | — | headline|fallback|self_test | samples.csv column case_class; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `evidence_class` | string | — | measured|modeled|observed | samples.csv column evidence_class; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `flags` | string | — | — | samples.csv column flags; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |

### `coverage.csv`

Rows: 532 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `run_id` | number | identifier | — | Measured run identifier (empty for pure census lanes). |
| `host_id` | number | identifier | — | Host identifier (empty for pure census lanes). |
| `case_id` | number | identifier | — | coverage.csv column case_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `slice_id` | number | identifier | — | coverage.csv column slice_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `jit_cache_mode` | string | — | none|warm|cold | coverage.csv column jit_cache_mode; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `arm` | string | — | shell|pj_serial|pj_j4|pj_default|pj_sh | coverage.csv column arm; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `expected` | string | — | — | coverage.csv column expected; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `status` | string | — | ok|skipped|failed|present|missing | present, skipped, failed, or missing; skipped rows carry skip_reason. |
| `skip_reason` | string | — | — | coverage.csv column skip_reason; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `source_file` | string | — | — | coverage.csv column source_file; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |

### `hosts.csv`

Rows: 2 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `run_id` | number | identifier | — | Measured run identifier (empty for pure census lanes). |
| `host_id` | number | identifier | — | Host identifier (empty for pure census lanes). |
| `host_label` | string | — | — | hosts.csv column host_label; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `is_primary_host` | integer | count | — | hosts.csv column is_primary_host; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `run_kind` | string | — | — | hosts.csv column run_kind; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `os` | string | — | — | hosts.csv column os; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `kernel` | string | — | — | hosts.csv column kernel; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `arch` | string | — | — | hosts.csv column arch; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `platform` | string | — | — | hosts.csv column platform; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `emulated` | integer | count | — | hosts.csv column emulated; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `cpu_model` | string | — | — | hosts.csv column cpu_model; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `logical_cpus` | string | — | — | hosts.csv column logical_cpus; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `cgroup_cpu_max` | string | — | — | hosts.csv column cgroup_cpu_max; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `cgroup_cpuset` | string | — | — | hosts.csv column cgroup_cpuset; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `cgroup_memory_max` | string | — | — | hosts.csv column cgroup_memory_max; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `image_digest` | string | — | — | hosts.csv column image_digest; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `base_image_digest` | string | — | — | hosts.csv column base_image_digest; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `apt_snapshot` | string | — | — | hosts.csv column apt_snapshot; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `apt_packages` | string | — | — | hosts.csv column apt_packages; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `packages_lock_sha256` | number | identifier | — | hosts.csv column packages_lock_sha256; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `tool_paths` | string | — | — | hosts.csv column tool_paths; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `tool_versions` | string | — | — | hosts.csv column tool_versions; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `path_env` | string | — | — | hosts.csv column path_env; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `shell_path` | string | — | — | hosts.csv column shell_path; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `shell_version` | string | — | — | hosts.csv column shell_version; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `pj_version` | string | — | — | hosts.csv column pj_version; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `pj_sha256` | number | identifier | — | hosts.csv column pj_sha256; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `bench_suite_sha256` | number | identifier | — | hosts.csv column bench_suite_sha256; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `git_commit` | string | — | — | hosts.csv column git_commit; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `git_dirty` | string | — | — | hosts.csv column git_dirty; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `manifest_sha256` | number | identifier | — | hosts.csv column manifest_sha256; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `runs` | string | — | — | hosts.csv column runs; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `warmups` | string | — | — | hosts.csv column warmups; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `min_claim_runs` | string | — | — | hosts.csv column min_claim_runs; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `bootstrap_seed` | string | — | — | hosts.csv column bootstrap_seed; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `slice_targets` | string | — | — | hosts.csv column slice_targets; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `max_load` | string | — | — | hosts.csv column max_load; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `host_headline_eligible` | integer | count | — | hosts.csv column host_headline_eligible; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `started_utc` | number | UTC timestamp | — | hosts.csv column started_utc; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `finished_utc` | number | UTC timestamp | — | hosts.csv column finished_utc; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |

### `cases.csv`

Rows: 26 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `case_id` | number | identifier | — | cases.csv column case_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `case_label` | string | — | — | cases.csv column case_label; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `segment` | string | — | search_extraction|analysis_aggregation|coding_tasks|fallback|self_test | cases.csv column segment; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `case_class` | string | — | headline|fallback|self_test | cases.csv column case_class; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `corpus_id` | number | identifier | — | cases.csv column corpus_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `corpus_label` | string | — | — | cases.csv column corpus_label; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `license` | string | — | — | cases.csv column license; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `attribution` | string | — | — | cases.csv column attribution; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `provenance` | string | — | — | cases.csv column provenance; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `pipeline_display` | string | — | — | cases.csv column pipeline_display; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `sizes` | string | — | — | cases.csv column sizes; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `jit_cache_modes` | string | — | — | cases.csv column jit_cache_modes; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `notes` | string | — | — | cases.csv column notes; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |

### `assumptions.csv`

Rows: 13 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `assumption_id` | number | identifier | — | assumptions.csv column assumption_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `scope` | string | — | — | assumptions.csv column scope; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `name` | string | — | — | assumptions.csv column name; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `value` | number | — | — | assumptions.csv column value; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `unit` | string | — | — | assumptions.csv column unit; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `editable` | string | — | — | Whether the assumption is an editable calculator input (yes/no). |
| `notes` | string | — | — | assumptions.csv column notes; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |

### `funnel.csv`

Rows: 6 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `run_id` | number | identifier | — | Measured run identifier (empty for pure census lanes). |
| `host_id` | number | identifier | — | Host identifier (empty for pure census lanes). |
| `source_id` | number | identifier | — | funnel.csv column source_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `source_label` | string | — | — | funnel.csv column source_label; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `source_kind` | string | — | — | funnel.csv column source_kind; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `lane` | string | — | — | funnel.csv column lane; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `stage_order` | integer | count | — | funnel.csv column stage_order; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `stage_id` | number | identifier | — | funnel.csv column stage_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `stage_label` | string | — | — | funnel.csv column stage_label; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `numerator` | integer | count | — | funnel.csv column numerator; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `denominator` | integer | count | — | funnel.csv column denominator; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `proportion` | number | ratio | — | funnel.csv column proportion; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `ci_low` | number | — | — | funnel.csv column ci_low; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `ci_high` | number | — | — | funnel.csv column ci_high; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `ci_method` | string | — | — | funnel.csv column ci_method; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `n_tasks` | integer | count | — | funnel.csv column n_tasks; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `evidence_class` | string | — | measured|modeled|observed | funnel.csv column evidence_class; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `notes` | string | — | — | Locale envelope (LC_ALL=C) is recorded here as an assumption, not a count stage. |

### `templates.csv`

Rows: 53 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `source_id` | number | identifier | — | templates.csv column source_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `rank` | integer | count | — | templates.csv column rank; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `template_id` | number | identifier | — | templates.csv column template_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `template_label` | string | — | — | templates.csv column template_label; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `category` | string | — | eligible|ineligible | templates.csv column category; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `count` | integer | count | — | templates.csv column count; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `share_of_commands` | number | ratio | — | templates.csv column share_of_commands; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `share_of_pipelines` | number | ratio | — | templates.csv column share_of_pipelines; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |

### `per_task.csv`

Rows: 20 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `source_id` | number | identifier | — | per_task.csv column source_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `task_id` | number | identifier | — | per_task.csv column task_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `mode` | string | — | — | per_task.csv column mode; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `instance_id` | number | identifier | — | per_task.csv column instance_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `command_count` | integer | count | — | per_task.csv column command_count; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `single_pipeline_count` | integer | count | — | per_task.csv column single_pipeline_count; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `static_eligible_count` | integer | count | — | per_task.csv column static_eligible_count; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `eligible_share` | number | ratio | — | per_task.csv column eligible_share; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `replay_fused_count` | string | — | — | per_task.csv column replay_fused_count; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `replay_parallel_count` | string | — | — | per_task.csv column replay_parallel_count; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |

### `replay_per_task.csv`

Rows: 120 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `run_id` | number | identifier | — | Measured run identifier (empty for pure census lanes). |
| `host_id` | number | identifier | — | Host identifier (empty for pure census lanes). |
| `source_id` | number | identifier | — | replay_per_task.csv column source_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `task_id` | number | identifier | — | replay_per_task.csv column task_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `mode` | string | — | — | replay_per_task.csv column mode; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `instance_id` | number | identifier | — | replay_per_task.csv column instance_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `eligible_commands` | integer | count | — | replay_per_task.csv column eligible_commands; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `mapped_commands` | integer | count | — | replay_per_task.csv column mapped_commands; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `mapped_coverage` | number | ratio | — | replay_per_task.csv column mapped_coverage; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `size_class` | string | — | — | replay_per_task.csv column size_class; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `arm` | string | — | shell|pj_serial|pj_j4|pj_default|pj_sh | replay_per_task.csv column arm; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `wall_saved_s` | number | s | — | replay_per_task.csv column wall_saved_s; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `cpu_saved_s` | number | s | — | replay_per_task.csv column cpu_saved_s; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `fallback_overhead_s` | number | s | — | replay_per_task.csv column fallback_overhead_s; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `modeled_net_wall_s` | number | s | — | replay_per_task.csv column modeled_net_wall_s; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `modeled_net_cpu_s` | number | s | — | replay_per_task.csv column modeled_net_cpu_s; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `evidence_class` | string | — | measured|modeled|observed | replay_per_task.csv column evidence_class; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |

### `scenarios.csv`

Rows: 66 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `run_id` | number | identifier | — | Measured run identifier (empty for pure census lanes). |
| `host_id` | number | identifier | — | Host identifier (empty for pure census lanes). |
| `source_id` | number | identifier | — | scenarios.csv column source_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `scope` | string | — | — | scenarios.csv column scope; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `per_basis` | string | — | — | per_1000_eligible_calls (measured) or per_1000_coding_tasks (modeled). |
| `arm` | string | — | shell|pj_serial|pj_j4|pj_default|pj_sh | scenarios.csv column arm; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `size_class` | string | — | — | scenarios.csv column size_class; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `scenario_id` | number | identifier | — | scenarios.csv column scenario_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `vcpu_hour_usd` | number | USD | — | scenarios.csv column vcpu_hour_usd; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `vcpus` | number | vCPUs | — | scenarios.csv column vcpus; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `critical_path` | number | ratio | — | scenarios.csv column critical_path; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `metric` | string | — | — | Wall/CPU/agent/container/USD metric; llm_cost_delta_usd is always 0 (no token savings claimed). |
| `value` | number | — | — | scenarios.csv column value; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `unit` | string | — | — | scenarios.csv column unit; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `evidence_class` | string | — | measured|modeled|observed | scenarios.csv column evidence_class; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `coverage` | string | — | — | scenarios.csv column coverage; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `formula_version` | string | — | — | scenarios.csv column formula_version; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `notes` | string | — | — | scenarios.csv column notes; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |

### `sensitivity.csv`

Rows: 16 (excluding header).

| Column | Type | Unit | Allowed values | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | integer | count | — | Schema version of this table (1). |
| `run_id` | number | identifier | — | Measured run identifier (empty for pure census lanes). |
| `host_id` | number | identifier | — | Host identifier (empty for pure census lanes). |
| `source_id` | number | identifier | — | sensitivity.csv column source_id; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `lever` | string | — | — | One-way lever: vcpu_hour_usd, vcpus, critical_path, or size_class. |
| `arm` | string | — | shell|pj_serial|pj_j4|pj_default|pj_sh | sensitivity.csv column arm; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `low_input` | string | — | — | sensitivity.csv column low_input; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `base_input` | string | — | — | sensitivity.csv column base_input; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `high_input` | string | — | — | sensitivity.csv column high_input; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `metric` | string | — | — | sensitivity.csv column metric; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `low_value` | number | — | — | sensitivity.csv column low_value; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `base_value` | number | — | — | sensitivity.csv column base_value; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `high_value` | number | — | — | sensitivity.csv column high_value; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `unit` | string | — | — | sensitivity.csv column unit; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `per_basis` | string | — | — | sensitivity.csv column per_basis; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `evidence_class` | string | — | measured|modeled|observed | sensitivity.csv column evidence_class; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `formula_version` | string | — | — | sensitivity.csv column formula_version; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |
| `notes` | string | — | — | sensitivity.csv column notes; see DATA_DICTIONARY.md for types, units, ordering, and guardrails. |

## Labels, ordering, precision, and nulls

- `evidence_class`: `measured`, `modeled`, or deferred `observed`. Labels are separate from `outcome`.
- `outcome`: `faster` requires `headline_eligible=1`, `n >= 5`, `ci_low > 1.0`, and `ci_low <= ci_high`; `regression` requires `headline_eligible=1` and `ci_high < 1.0`; CI spanning 1.0 or `n < 5` is `inconclusive`; the shell arm is `baseline`; fallback, self-test, skipped, modeled, and zero-baseline rows are `not_applicable`.
- Canonical ordering: hosts primary-first then `host_id`; rows within tables sort by run, host, case, slice order (`xs`,`s`,`m`,`l`), cache mode (`none`,`warm`,`cold`), arm, metric, statistic (or documented table key). Same inputs produce byte-identical files; shuffled input order produces the same canonical ordering.
- Precision: raw measured values keep microsecond/ratio precision in CSV (6 decimal places for ms/ratios/percent); round only at display. Decimal dot, UTF-8, RFC 4180 quoting, LF line endings. No thousands separators.
- Nulls/skips: blank `value`/`ci_low`/`ci_high` mean skipped/failed (`status` + `skip_reason`) or zero-denominator ratios flagged `zero_denominator` (or `zero_cpu_baseline`); non-finite numbers never appear. Failed rows stay `status=failed` and are never relabeled skipped.

## Guardrails

- Never pool hosts, sources, cases, or slice sizes; host_id and source_id exist on every row.
- pj_default jobs are host-specific and never used for USD pricing; only pj_serial and pj_j4 enter pricing inputs.
- Raw runs default n=7 (smoke n=1); every raw sample is in samples.csv; no smoothing; no significance stars.
- Inconclusive = outcome=inconclusive (CI spans 1.0 or n<min_claim_runs); never show as a win.
- evidence_class separates measured, modeled, and deferred observed; modeled rows are never headline claims.
- Cold and warm JIT rows stay separate (jit_cache_mode).
- Per-case noisy, emulated host, dirty source, and skipped rows are excluded from headline via headline_eligible=0 + exclusion_reason.
- Claims cover only the curated eligible catalog, not all shell pipelines.
- No raw commands or corpus contents appear in exports; only aggregates, normalized templates, and measured/modeled numbers.
- Skipped rows are explicit (coverage.csv and blank-metric observations.csv rows with skip_reason); failed rows stay failed.

## Chart map (`charts.json`)

| chart_id | Question | Files |
| --- | --- | --- |
| `speedup_by_size` | How does speedup scale with input size per segment? | observations.csv |
| `arm_comparison` | How do serial fusion, 4-job, and default jobs compare per case? | observations.csv |
| `wall_vs_cpu_tradeoff` | When does a wall-time win cost more CPU? | observations.csv |
| `cold_vs_warm_tier2` | What does first-call JIT compile cost? | observations.csv |
| `fallback_overhead` | What happens when pj falls back or uses a wrapper? | observations.csv, coverage.csv |
| `routing_funnel` | Which commands can pj fuse? | funnel.csv, assumptions.csv |
| `template_frequency` | Which pipeline shapes dominate? | templates.csv |
| `per_task_views` | How many eligible commands per task and what is modeled savings? | per_task.csv, replay_per_task.csv |
| `savings_tornado` | Which assumption drives modeled USD/wall savings? | sensitivity.csv |
| `where_not_helped` | What is slower, inconclusive, or skipped? | observations.csv, coverage.csv, assumptions.csv |

Every chart specification in `charts.json` lists real files and columns included in this export; see `manifest.json` for input/output SHA-256 hashes and row counts.
