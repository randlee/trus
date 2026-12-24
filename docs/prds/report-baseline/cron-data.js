const CronPreview = {
  "CronSchedule": {
    "kind": "struct",
    "uses": [
      "CronJob",
      "CronInvokeError"
    ],
    "schema": {
      "type": "object",
      "properties": {
        "id": {
          "type": "integer"
        },
        "name": {
          "type": "string"
        },
        "cron": {
          "type": "string"
        },
        "job": {
          "$ref": "CronJob"
        },
        "input": {},
        "enabled": {
          "type": "boolean"
        },
        "next_due_at": {
          "type": "string"
        },
        "last_run_at": {
          "anyOf": [
            {
              "type": "string"
            },
            {
              "type": "null"
            }
          ]
        },
        "last_error": {
          "anyOf": [
            {
              "$ref": "CronInvokeError"
            },
            {
              "type": "null"
            }
          ]
        }
      },
      "required": [
        "id",
        "name",
        "cron",
        "job",
        "input",
        "enabled",
        "next_due_at",
        "last_run_at",
        "last_error"
      ],
      "additionalProperties": false
    },
    "rust": "/// A configured cron schedule and its execution status.\n#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]\n#[cfg_attr(feature = \"schema\", derive(schemars::JsonSchema, ToSchema))]\npub struct CronSchedule {\n    /// Identifier of the schedule.\n    pub id: i64,\n    /// Name supplied on creation.\n    pub name: String,\n    /// Cron expression interpreted in UTC.\n    pub cron: String,\n    /// Invoker configuration.\n    pub job: CronJob,\n    /// JSON supplied to the invocation.\n    pub input: Value,\n    /// Whether automatic execution is enabled.\n    pub enabled: bool,\n    /// Scheduled next invocation as an RFC 3339 timestamp.\n    pub next_due_at: String,\n    /// Most recent invocation as an RFC 3339 timestamp, if it ran.\n    pub last_run_at: Option<String>,\n    /// Failure of the latest invocation, if it failed.\n    pub last_error: Option<CronInvokeError>,\n}",
    "typescript": "",
    "c": "",
    "model": "class CronSchedule(BaseModel):\n    id: int\n    name: str\n    cron: str\n    job: CronJob\n    input: JsonValue\n    enabled: bool\n    next_due_at: str\n    last_run_at: str | None\n    last_error: CronInvokeError | None",
    "modelBefore": "",
    "schemaBefore": null,
    "examples": [
      [
        "{\n  \"id\": 1,\n  \"name\": \"wire\",\n  \"cron\": \"0 * * * * *\",\n  \"job\": {\n    \"kind\": \"process\",\n    \"spec\": {},\n    \"timeout\": {\n      \"secs\": 1,\n      \"nanos\": 7\n    }\n  },\n  \"input\": null,\n  \"enabled\": true,\n  \"next_due_at\": \"2026-01-01T00:00:00Z\",\n  \"last_run_at\": \"2025-12-31T23:59:59Z\",\n  \"last_error\": null\n}",
        "{\n  \"id\": 1,\n  \"name\": \"wire\",\n  \"cron\": \"0 * * * * *\",\n  \"job\": {\n    \"kind\": \"process\",\n    \"spec\": {},\n    \"timeout\": {\n      \"secs\": 1,\n      \"nanos\": 7\n    }\n  },\n  \"input\": null,\n  \"enabled\": true,\n  \"next_due_at\": \"2026-01-01T00:00:00Z\",\n  \"last_run_at\": \"2025-12-31T23:59:59Z\",\n  \"last_error\": null\n}",
        "crates/daemon/src/cron.rs \u00b7 cron_mirror_matches_live_json (input fixture)"
      ]
    ],
    "members": [
      [
        "id",
        "integer",
        "Required"
      ],
      [
        "name",
        "string",
        "Required"
      ],
      [
        "cron",
        "string",
        "Required"
      ],
      [
        "job",
        "CronJob",
        "Required"
      ],
      [
        "input",
        "JSON / union",
        "Required"
      ],
      [
        "enabled",
        "boolean",
        "Required"
      ],
      [
        "next_due_at",
        "string",
        "Required"
      ],
      [
        "last_run_at",
        "JSON / union",
        "Required"
      ],
      [
        "last_error",
        "JSON / union",
        "Required"
      ]
    ],
    "risk": "New",
    "before": "\u2014",
    "after": "struct, 9 members",
    "change": "New type",
    "planned": false,
    "schemaSource": "Preview schema based on Rust fields. This type is absent from the checked-in OpenAPI and generated TypeScript at 9d89a69.",
    "usedBy": [],
    "digest": "41bdd1cfad8b1c7c698f90cbe82f7c5806c110a55f2628ceaad353027195840a"
  },
  "CronJob": {
    "kind": "struct",
    "uses": [],
    "schema": {
      "type": "object",
      "properties": {
        "kind": {
          "type": "string"
        },
        "spec": {},
        "timeout": {
          "type": "object",
          "properties": {
            "secs": {
              "type": "integer",
              "minimum": 0
            },
            "nanos": {
              "type": "integer",
              "minimum": 0,
              "maximum": 999999999
            }
          },
          "required": [
            "secs",
            "nanos"
          ],
          "additionalProperties": false
        }
      },
      "required": [
        "kind",
        "spec",
        "timeout"
      ],
      "additionalProperties": false
    },
    "rust": "/// The invoker selected by a cron schedule.\n#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]\n#[serde(deny_unknown_fields)]\n#[cfg_attr(feature = \"schema\", derive(schemars::JsonSchema, ToSchema))]\n#[cfg_attr(feature = \"cli\", derive(clap::Args))]\npub struct CronJob {\n    /// Invoker kind.\n    #[cfg_attr(feature = \"cli\", arg(long))]\n    pub kind: String,\n    /// JSON describing the job for that kind.\n    #[cfg_attr(feature = \"cli\", arg(long = \"spec-json\", value_parser = parse_json::<Value>))]\n    pub spec: Value,\n    /// Maximum runtime of one invocation.\n    #[cfg_attr(feature = \"cli\", arg(long = \"timeout-ms\", value_parser = parse_timeout, default_value = \"60000\"))]\n    #[cfg_attr(feature = \"schema\", schema(value_type = CronTimeout))]\n    pub timeout: Duration,\n}",
    "typescript": "",
    "c": "",
    "model": "class CronTimeout(BaseModel):\n    secs: int = Field(ge=0)\n    nanos: int = Field(ge=0, le=999_999_999)\n\nclass CronJob(BaseModel):\n    model_config = ConfigDict(extra=\"forbid\")\n    kind: str\n    spec: JsonValue\n    timeout: CronTimeout",
    "modelBefore": "",
    "schemaBefore": null,
    "examples": [
      [
        "{\n  \"kind\": \"process\",\n  \"spec\": {},\n  \"timeout\": {\n    \"secs\": 1,\n    \"nanos\": 7\n  }\n}",
        "{\n  \"kind\": \"process\",\n  \"spec\": {},\n  \"timeout\": {\n    \"secs\": 1,\n    \"nanos\": 7\n  }\n}",
        "crates/daemon/src/cron.rs \u00b7 cron_mirror_matches_live_json (job round-trip fixture)"
      ]
    ],
    "members": [
      [
        "kind",
        "string",
        "Required"
      ],
      [
        "spec",
        "JSON / union",
        "Required"
      ],
      [
        "timeout",
        "object",
        "Required"
      ]
    ],
    "risk": "New",
    "before": "\u2014",
    "after": "struct, 3 members",
    "change": "New type",
    "planned": false,
    "schemaSource": "Preview schema based on Rust fields. This type is absent from the checked-in OpenAPI and generated TypeScript at 9d89a69.",
    "usedBy": [
      "CronSchedule"
    ],
    "digest": "67c88307fc13fd478c092d5603e36ce7ab0c10a38fa474dde90110e7f35758e0"
  },
  "CronInvokeError": {
    "kind": "struct",
    "uses": [],
    "schema": {
      "type": "object",
      "properties": {
        "kind": {
          "type": "string"
        },
        "message": {
          "type": "string"
        }
      },
      "required": [
        "kind",
        "message"
      ],
      "additionalProperties": false
    },
    "rust": "/// An invocation failure stored with a cron schedule.\n#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]\n#[cfg_attr(feature = \"schema\", derive(schemars::JsonSchema, ToSchema))]\npub struct CronInvokeError {\n    /// Machine-readable failure category.\n    pub kind: String,\n    /// Explanation of the failure.\n    pub message: String,\n}",
    "typescript": "",
    "c": "",
    "model": "class CronInvokeError(BaseModel):\n    model_config = ConfigDict(extra=\"forbid\")\n    kind: str\n    message: str",
    "modelBefore": "",
    "schemaBefore": null,
    "examples": [
      [
        "{\n  \"kind\": \"timed_out\",\n  \"message\": \"TimedOut: failure\"\n}",
        "{\n  \"kind\": \"timed_out\",\n  \"message\": \"TimedOut: failure\"\n}",
        "crates/daemon/src/cron.rs \u00b7 cron_mirror_matches_live_json (TimedOut expected result)"
      ]
    ],
    "members": [
      [
        "kind",
        "string",
        "Required"
      ],
      [
        "message",
        "string",
        "Required"
      ]
    ],
    "risk": "New",
    "before": "\u2014",
    "after": "struct, 2 members",
    "change": "New type",
    "planned": false,
    "schemaSource": "Preview schema based on Rust fields. This type is absent from the checked-in OpenAPI and generated TypeScript at 9d89a69.",
    "usedBy": [
      "CronSchedule"
    ],
    "digest": "6fe6fe551c9213765ecf83f60ce8edb18f64481a0773cc84ac21031e7f22961e"
  },
  "CronOutput": {
    "kind": "array",
    "uses": [],
    "schema": {
      "type": "array",
      "items": {}
    },
    "rust": "/// Values emitted by the triggered invocation, in emission order.\n#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]\n#[serde(transparent)]\n#[cfg_attr(feature = \"schema\", derive(schemars::JsonSchema, ToSchema))]\npub struct CronOutput(pub Vec<Value>);",
    "typescript": "",
    "c": "",
    "model": "class CronOutput(RootModel[list[JsonValue]]):\n    pass",
    "modelBefore": "",
    "schemaBefore": null,
    "examples": [
      [
        "[\n  {\n    \"row\": 1\n  },\n  null\n]",
        "[\n  {\n    \"row\": 1\n  },\n  null\n]",
        "crates/daemon/src/cron.rs \u00b7 cron_mirror_matches_live_json (serialized sc_invoke::Output)"
      ]
    ],
    "members": [
      [
        "items",
        "JSON values",
        "In invocation order"
      ]
    ],
    "risk": "New",
    "before": "\u2014",
    "after": "array, ordered JSON values",
    "change": "New type",
    "planned": false,
    "schemaSource": "Preview schema based on Rust fields. This type is absent from the checked-in OpenAPI and generated TypeScript at 9d89a69.",
    "usedBy": [],
    "digest": "45425c5a9b4aa13e219862c3677b870ffb3b21350016317fbf210e9639cdb91a"
  },
  "CreateWidget": {
    "kind": "struct",
    "uses": [],
    "usedBy": [],
    "schema": {
      "description": "Body of `widget.create`.",
      "properties": {
        "name": {
          "$ref": "#/components/schemas/WidgetName",
          "description": "Caller-supplied widget name. Blank names are rejected by the service.\n\nNames longer than [`MAX_WIDGET_NAME_LEN`] bytes are rejected at this\ntype before the service runs."
        }
      },
      "required": [
        "name"
      ],
      "type": "object"
    },
    "schemaRefs": {
      "WidgetName": {
        "description": "At most 256 bytes",
        "type": "string"
      }
    },
    "rust": "/// Body of `widget.create`.\n#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]\n#[cfg_attr(feature = \"schema\", derive(schemars::JsonSchema, ToSchema))]\n#[cfg_attr(feature = \"cli\", derive(clap::Args))]\npub struct CreateWidget {\n    /// Caller-supplied widget name. Blank names are rejected by the service.\n    ///\n    /// Names longer than [`MAX_WIDGET_NAME_LEN`] bytes are rejected at this\n    /// type before the service runs.\n    #[cfg_attr(feature = \"cli\", arg(long))]\n    pub name: WidgetName,\n}",
    "typescript": "        CreateWidget: {\n            /**\n             * @description Caller-supplied widget name. Blank names are rejected by the service.\n             *\n             *     Names longer than [`MAX_WIDGET_NAME_LEN`] bytes are rejected at this\n             *     type before the service runs.\n             */\n            name: components[\"schemas\"][\"WidgetName\"];\n        };",
    "c": "",
    "model": "class CreateWidget(BaseModel):\n    name: str",
    "modelBefore": "",
    "schemaBefore": null,
    "examples": [
      [
        "{\"name\":\"demo\"}",
        null,
        "crates/cli/tests/widget.rs \u00b7 widget.create test request"
      ]
    ],
    "members": [
      [
        "name",
        "WidgetName",
        "Required"
      ]
    ],
    "risk": "New",
    "before": "\u2014",
    "after": "Widget name",
    "change": "First release",
    "schemaSource": "api/openapi.json \u00b7 CreateWidget and WidgetName",
    "digest": "6e6b28a375a8b42c5d1f64bf5396496c8f503ee36f7ae56a1d7d39223dc943b6"
  },
  "CreateWidget@0.2": {
    "kind": "struct",
    "uses": [],
    "usedBy": [],
    "schema": {
      "description": "Body of `widget.create`.",
      "properties": {
        "name": {
          "$ref": "#/components/schemas/WidgetName",
          "description": "Caller-supplied widget name. Blank names are rejected by the service.\n\nNames longer than [`MAX_WIDGET_NAME_LEN`] bytes are rejected at this\ntype before the service runs."
        },
        "description": {
          "description": "Optional description shown alongside the widget name.",
          "type": [
            "string",
            "null"
          ]
        }
      },
      "required": [
        "name"
      ],
      "type": "object"
    },
    "schemaRefs": {
      "WidgetName": {
        "description": "At most 256 bytes",
        "type": "string"
      }
    },
    "rust": "/// Body of `widget.create`.\n#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]\n#[cfg_attr(feature = \"schema\", derive(schemars::JsonSchema, ToSchema))]\n#[cfg_attr(feature = \"cli\", derive(clap::Args))]\npub struct CreateWidget {\n    /// Caller-supplied widget name. Blank names are rejected by the service.\n    ///\n    /// Names longer than [`MAX_WIDGET_NAME_LEN`] bytes are rejected at this\n    /// type before the service runs.\n    #[cfg_attr(feature = \"cli\", arg(long))]\n    pub name: WidgetName,\n    /// Optional description shown alongside the widget name.\n    #[serde(default, skip_serializing_if = \"Option::is_none\")]\n    #[cfg_attr(feature = \"cli\", arg(long))]\n    pub description: Option<String>,\n}",
    "typescript": "        CreateWidget: {\n            /**\n             * @description Caller-supplied widget name. Blank names are rejected by the service.\n             *\n             *     Names longer than [`MAX_WIDGET_NAME_LEN`] bytes are rejected at this\n             *     type before the service runs.\n             */\n            name: components[\"schemas\"][\"WidgetName\"];\n            description?: string | null;\n        };",
    "c": "",
    "model": "class CreateWidget(BaseModel):\n    name: str\n    description: str | None = None",
    "modelBefore": "class CreateWidget(BaseModel):\n    name: str",
    "schemaBefore": {
      "description": "Body of `widget.create`.",
      "properties": {
        "name": {
          "$ref": "#/components/schemas/WidgetName",
          "description": "Caller-supplied widget name. Blank names are rejected by the service.\n\nNames longer than [`MAX_WIDGET_NAME_LEN`] bytes are rejected at this\ntype before the service runs."
        }
      },
      "required": [
        "name"
      ],
      "type": "object"
    },
    "examples": [
      [
        "{\"name\":\"demo\"}",
        null,
        "crates/cli/tests/widget.rs \u00b7 widget.create test request"
      ]
    ],
    "members": [
      [
        "name",
        "WidgetName",
        "Required"
      ],
      [
        "description",
        "string or null",
        "Optional"
      ]
    ],
    "risk": "New",
    "before": "name: WidgetName",
    "after": "name: WidgetName; description?: string",
    "change": "Added optional description",
    "schemaSource": "Preview proposal based on api/openapi.json. The description member is a sample change for review.",
    "digest": "b0d79cc64121708b872f88ad811c39e40da4dd00b32dee22803239310ee91819",
    "rustBefore": "/// Body of `widget.create`.\n#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]\n#[cfg_attr(feature = \"schema\", derive(schemars::JsonSchema, ToSchema))]\n#[cfg_attr(feature = \"cli\", derive(clap::Args))]\npub struct CreateWidget {\n    /// Caller-supplied widget name. Blank names are rejected by the service.\n    ///\n    /// Names longer than [`MAX_WIDGET_NAME_LEN`] bytes are rejected at this\n    /// type before the service runs.\n    #[cfg_attr(feature = \"cli\", arg(long))]\n    pub name: WidgetName,\n}",
    "typescriptBefore": "        CreateWidget: {\n            /**\n             * @description Caller-supplied widget name. Blank names are rejected by the service.\n             *\n             *     Names longer than [`MAX_WIDGET_NAME_LEN`] bytes are rejected at this\n             *     type before the service runs.\n             */\n            name: components[\"schemas\"][\"WidgetName\"];\n        };",
    "previewProposal": true
  }
};
