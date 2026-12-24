// Stable type-release wire names.
export type Digest = string;
export type TypeKey = {name:string;version:string};
export type Pin = {key:TypeKey;digest:Digest};
export type TypeState = "draft"|"proposed"|"locked"|"released";
export type Outcome = "pass"|"fail"|"skip";
export type Action = "lock"|"unlock"|"release";
export type CaseKey = {repo:string;language:string;suite:string;case_id:string};
export type Sample = {id:string;valid:boolean;input:string;expected:string|null;source:string};
export type Definition = {
  kind:string;model:string;schema:string;renderings:Record<string,string>;samples:Sample[];
  layout:unknown;enum_text:unknown;references:TypeKey[];required_cases:CaseKey[];
};
export type SchemaMatch = {model_hash:Digest;schema_hash:Digest;outcome:Outcome;command:string};
export type AddRequest = {key:TypeKey;definition:Definition;schema_match:SchemaMatch};
export type FirstReview = {pin:Pin;reviewer:string;outcome:Outcome;notes:string};
export type SignOff = {stage:"first"|"qa";reviewer:string;outcome:Outcome;notes:string;at:number;evidence_digest:Digest|null};
export type Artifact = {path:string;digest:Digest};
export type CaseReport = {case:CaseKey;outcome:Outcome;repo_url:string;commit:string;command:string;artifacts:Artifact[]};
export type QaReview = {reviewer:string;evidence_digest:Digest;outcome:Outcome;notes:string};
export type EvidenceInput = {kind:"report";data:CaseReport}|{kind:"qa";data:QaReview};
export type EvidenceRequest = {pin:Pin;lock_id:string;evidence:EvidenceInput};
export type ReviewedType = {pin:Pin;review_token:Digest};
export type GroupRequest = {action:Action;selection:ReviewedType[]};
export type ErrorCode = "INPUT_INVALID"|"NOT_FOUND"|"PIN_MISMATCH"|"STATE_CONFLICT"|
    "EVIDENCE_REQUIRED"|"DEPENDENCY_UNRELEASED"|"SESSION_REQUIRED"|"UNAVAILABLE";
export type Fault = {code:ErrorCode;message:string};
export type Omission = {key:TypeKey;code:ErrorCode;reason:string};
export type GroupReview = {group:GroupRequest;omitted:Omission[]};
export type HistoryEntry = {action:Action|"propose";actor:string;at:number};
export type ExportDocument = {definition_json:string};
export type StoredType = {
  pin:Pin;definition:Definition;schema_match:SchemaMatch;state:TypeState;
  sign_offs:SignOff[];lock_id:string|null;
  reports:CaseReport[];evidence_digest:Digest;review_token:Digest;history:HistoryEntry[];used_by:Pin[];
};
export type TypeSummary = {
  pin:Pin;kind:string;state:TypeState;previous:Pin|null;before:string|null;
  after:string;change:"added"|"changed"|"unchanged";release_blocker:Omission|null;review_token:Digest;
  released_order:number|null;released_at:number|null;passing_languages:string[];last_change:HistoryEntry|null;
};
export type SignInRequest = {name:string;password:string};
export type SessionInfo = {name:string;expires_at:number};
export type TrusResponse<T> = {ok:true;data:T}|{ok:false;error:Fault};
