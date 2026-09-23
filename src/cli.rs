use clap::{Args, Parser, Subcommand, ValueEnum};

fn parse_nonzero_usize(s: &str) -> Result<usize, String> {
    let n: usize = s.parse().map_err(|e| format!("{e}"))?;
    if n == 0 {
        return Err("value must be at least 1".to_string());
    }
    Ok(n)
}

#[derive(Parser)]
#[command(name = "mx")]
#[command(about = "Tsunderground CLI - memory, workflow, and identity tooling")]
#[command(version)]
#[command(after_help = "Run `mx docs` for full documentation as Markdown")]
pub struct Cli {
    /// Enable verbose output (show connection logs)
    #[arg(short = 'v', long, global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)]
pub enum Commands {
    /// Knowledge base operations (CRUD, search, wake, facts)
    Memory {
        #[command(subcommand)]
        command: MemoryCommands,
    },

    /// Create an encoded git commit
    Commit {
        /// Commit message (human-readable, will be encoded)
        #[arg(required_unless_present_any = ["title", "encode_only"])]
        message: Option<String>,

        /// Stage all changes before committing
        #[arg(short = 'a', long)]
        all: bool,

        /// Push after committing
        #[arg(short, long)]
        push: bool,

        /// Only generate and print encoded message (don't commit)
        #[arg(long, conflicts_with_all = ["all", "push"])]
        encode_only: bool,

        /// Title text for PR-style encoding (requires --encode-only)
        #[arg(short, long, requires = "encode_only", requires = "body")]
        title: Option<String>,

        /// Body text for PR-style encoding (requires --encode-only)
        #[arg(short, long, requires = "encode_only", requires = "title")]
        body: Option<String>,

        /// Show the full encoded commit fields (Title/Body/Dejavu/Footer).
        /// Default output is just the footer line and `Committed.`
        #[arg(long, conflicts_with = "encode_only", conflicts_with_all = ["title", "body"])]
        show_encoded: bool,

        /// Preview what would be committed without mutating git state.
        /// Runs all encoding/validation logic but skips git commit and push.
        /// Output is prefixed with `[dry-run]`.
        #[arg(long, conflicts_with = "encode_only", conflicts_with_all = ["title", "body"])]
        dry_run: bool,
    },

    /// Pull request operations
    Pr {
        #[command(subcommand)]
        command: PrCommands,
    },

    /// GitHub sync operations
    Sync {
        #[command(subcommand)]
        command: SyncCommands,
    },

    /// GitHub operations
    Github {
        #[command(subcommand)]
        command: GithubCommands,
    },

    /// Wiki operations
    Wiki {
        #[command(subcommand)]
        command: WikiCommands,
    },

    /// Session export operations
    Session {
        #[command(subcommand)]
        command: SessionCommands,
    },

    /// Codex - session conversation archival
    Codex {
        #[command(subcommand)]
        command: CodexCommands,
    },

    /// Conversion utilities
    Convert {
        #[command(subcommand)]
        command: ConvertCommands,
    },

    /// Decoded git show (transparently decodes encoded commit messages)
    Show {
        /// Arguments passed to git show
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },

    /// Decoded git log (transparently decodes encoded commit messages)
    Log {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },

    /// [DEPRECATED] Tensor state encoding and decoding. Use `mx kv` instead.
    State {
        #[command(subcommand)]
        command: StateCommands,
    },

    /// Local key-value store for fast agent state
    Kv {
        #[command(subcommand)]
        command: KvCommands,
    },

    /// Trigger-based ambient memory over the kv store
    Doors {
        #[command(subcommand)]
        command: DoorsCommands,
    },

    /// Git worktree lifecycle management for Claude Code agent dispatches
    Worktree {
        #[command(subcommand)]
        command: WorktreeCommands,
    },

    /// Apply database schema migrations
    ///
    /// Connects to the database (respects MX_SURREAL_MODE) and applies
    /// the embedded schema. All statements use IF NOT EXISTS, so this is
    /// idempotent. Ignores MX_SKIP_SCHEMA -- if you run `mx migrate`
    /// explicitly, you want the schema applied.
    Migrate,

    /// Print the full mx documentation as Markdown
    Docs,
}

#[derive(Subcommand)]
pub enum ConvertCommands {
    /// Convert markdown to YAML for GitHub sync
    Md2yaml {
        /// Input file or directory
        input: String,

        /// Output directory (defaults to current directory)
        #[arg(short, long)]
        output: Option<String>,

        /// Dry run - show what would be created
        #[arg(long)]
        dry_run: bool,
    },

    /// Convert YAML to markdown for human reading
    Yaml2md {
        /// Input file or directory
        input: String,

        /// Output directory (defaults to current directory)
        #[arg(short, long)]
        output: Option<String>,

        /// Repository in owner/repo format (for GitHub URLs)
        #[arg(short, long)]
        repo: Option<String>,

        /// Dry run - show what would be created
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
/// [DEPRECATED] Tensor state subcommands. Use `mx kv` with structured data instead.
pub enum StateCommands {
    /// Encode state tensor from dimensional values
    Encode {
        /// Pipe-separated values (e.g., "0.3|0.2|0.7|0.8|0.4")
        values: Option<String>,

        /// Named dimension values (e.g., "temp=0.8 entropy=0.75 agency=0.4")
        #[arg(short = 'd', long, conflicts_with = "values", conflicts_with = "file")]
        dimensions: Option<String>,

        /// Read values from file (one value per line or pipe-separated)
        #[arg(short, long, conflicts_with = "values")]
        file: Option<String>,

        /// Schema ID or path (defaults to "tensor")
        #[arg(short, long)]
        schema: Option<String>,

        /// Interactive guided mode - walks through dimensions with anchors
        #[arg(short = 'g', long)]
        guided: bool,

        /// Output format: tensor (default), json, human, bootstrap
        #[arg(short = 'F', long, default_value = "tensor")]
        format: String,

        /// Include runes in output
        #[arg(long)]
        runes: bool,
    },

    /// Decode state tensor to human-readable format
    Decode {
        /// Encoded tensor string (e.g., "@state:crewu|0.3|0.2|...")
        input: Option<String>,

        /// Schema ID or path (inferred from input if not specified)
        #[arg(short, long)]
        schema: Option<String>,

        /// Output format: human (default), json, tensor, mood
        #[arg(short = 'F', long, default_value = "human")]
        format: String,
    },

    /// List available schemas
    Schemas {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// List moods for a schema
    Moods {
        /// Schema ID or path (defaults to "tensor")
        #[arg(short, long)]
        schema: Option<String>,

        /// Show specific mood details
        mood: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Show schema information (dimensions, moods)
    Info {
        /// Schema ID or path (defaults to "tensor")
        #[arg(short, long)]
        schema: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum PrCommands {
    /// Merge a pull request with encoded commit message
    Merge {
        /// PR number
        number: u32,

        /// Use rebase merge instead of squash (mutually exclusive with --merge-commit)
        #[arg(long, conflicts_with = "merge")]
        rebase: bool,

        /// Use standard merge commit instead of squash (mutually exclusive with --rebase)
        #[arg(long, name = "merge", conflicts_with = "rebase")]
        merge_commit: bool,

        /// Skip post-merge cleanup (don't switch to target branch or delete local source branch)
        #[arg(long)]
        no_cleanup: bool,

        /// Merge immediately with admin privileges, bypassing base-branch policy
        /// (e.g. REVIEW_REQUIRED). Passes --admin to gh while keeping mx's message
        /// encoded for the selected merge method. Mutually exclusive with --auto.
        /// clap's conflicts_with is symmetric, so declaring it once here also
        /// rejects --auto --admin; no need to repeat it on `auto`.
        #[arg(long, conflicts_with = "auto")]
        admin: bool,

        /// Merge automatically once all merge requirements are met. Passes --auto to
        /// gh while keeping mx's message encoded for the selected merge method.
        /// Mutually exclusive with --admin (enforced by the conflict declared on
        /// `admin`).
        #[arg(long)]
        auto: bool,
    },
}

#[derive(Subcommand)]
pub enum SyncCommands {
    /// Pull issues/discussions from GitHub to local YAML
    Pull {
        /// Repository (owner/repo format)
        repo: String,

        /// Output directory (defaults to $MX_HOME/cache/sync/<repo>)
        #[arg(short, long)]
        output: Option<String>,

        /// Dry run - show what would be pulled
        #[arg(long)]
        dry_run: bool,
    },

    /// Push local changes to GitHub
    Push {
        /// Repository (owner/repo format)
        repo: String,

        /// Input directory (defaults to $MX_HOME/cache/sync/<repo>)
        #[arg(short, long)]
        input: Option<String>,

        /// Dry run - show what would be pushed
        #[arg(long)]
        dry_run: bool,
    },

    /// Sync issues bidirectionally
    Issues {
        /// Repository (owner/repo format)
        repo: String,

        /// Dry run - show what would be synced
        #[arg(long)]
        dry_run: bool,
    },
}

/// Shared filter flags for search/list commands (extracted from duplicated definitions)
#[derive(Debug, Clone, Default, clap::Args)]
pub struct EntryFilter {
    /// Filter by category (comma-separated, see 'mx memory categories list' for valid names)
    #[arg(short, long, value_delimiter = ',')]
    pub category: Option<Vec<String>>,

    /// Output as JSON
    #[arg(long)]
    pub json: bool,

    /// Show only your private entries
    #[arg(long)]
    pub mine: bool,

    /// Include private entries (requires matching owner)
    #[arg(long)]
    pub include_private: bool,

    /// Minimum resonance level (filtered on time-decayed EFFECTIVE resonance)
    ///
    /// NOTE (#404): `list`/`search` filter on the decay-adjusted *effective*
    /// resonance, whereas `wake --min-resonance` filters on the *raw* stored
    /// value. The same numeric threshold can therefore include an entry under
    /// `wake` but exclude it here once decay is applied. This divergence is
    /// intentional for now and will be made explicit via a
    /// `--resonance-basis raw|decayed` flag in #404.
    #[arg(long)]
    pub min_resonance: Option<i32>,

    /// Maximum resonance level (filtered on time-decayed EFFECTIVE resonance)
    #[arg(long)]
    pub max_resonance: Option<i32>,

    /// Filter to entries WITH wake phrase
    #[arg(long)]
    pub has_wake_phrase: bool,

    /// Filter to entries WITHOUT wake phrase
    #[arg(long, conflicts_with = "has_wake_phrase")]
    pub missing_wake_phrase: bool,

    /// Filter to entries WITH anchors
    #[arg(long)]
    pub has_anchors: bool,

    /// Filter to entries WITHOUT anchors
    #[arg(long, conflicts_with = "has_anchors")]
    pub missing_anchors: bool,

    /// Filter to entries WITH resonance type
    #[arg(long)]
    pub has_resonance_type: bool,

    /// Filter to entries WITHOUT resonance type
    #[arg(long, conflicts_with = "has_resonance_type")]
    pub missing_resonance_type: bool,

    /// Limit number of results
    #[arg(long)]
    pub limit: Option<usize>,

    /// Filter by tags (can specify multiple: focus,rust) (matches any)
    #[arg(long, value_delimiter = ',')]
    pub tags: Option<Vec<String>>,

    /// Exclude entries whose tags prefix-match any of these comma-separated values (e.g. 'tier/' drops every entry tagged tier/<anything>). Specify once; comma-separate multiple prefixes -- repeating the flag is a parse error.
    // Option<String>, not Vec<String> like the neighboring `tags` field: this
    // deliberately mirrors wake-fetch's `--exclude-tags` for exact parse
    // parity, since both flow through the same `parse_exclude_prefixes`
    // trim/empty-drop logic. Repeating this flag (`--exclude-tags a
    // --exclude-tags b`) is a clap parse error (ArgumentConflict), not a
    // silent override -- pinned in the test module below.
    #[arg(long, value_name = "PREFIXES")]
    pub exclude_tags: Option<String>,

    /// With --json, drop the `embedding` vector from the output (emits
    /// `"embedding": null`, same shape as a never-embedded entry). Has no
    /// effect without --json: terminal output never includes the vector
    /// either way (Issue #438). Ignored with --semantic.
    #[arg(long)]
    pub omit_embedding: bool,
}

/// Sort order for `memory recent` results.
#[derive(Clone, Debug, ValueEnum)]
pub enum RecentSortOrder {
    /// Sort by creation time (most recent first)
    Chronological,
    /// Sort by effective resonance (highest first, decay-adjusted)
    Resonance,
}

#[derive(Subcommand)]
// The Add/Update variants carry many optional flags by design (clap arg structs);
// boxing individual fields would fight the destructuring in handlers. Mirrors the
// allow already on the top-level `Commands` enum above.
#[allow(clippy::large_enum_variant)]
pub enum MemoryCommands {
    /// Removed -- see follow-up for markdown ingest plans
    ///
    /// The export-then-edit-then-rebuild flow has no users on this codebase.
    /// A doctor command (`mx doctor memory rebuild`) covers the
    /// "export-wipe-reimport" recovery use case in a follow-up.
    /// TODO(legacy-state-cleanup): remove command stub after one release cycle.
    #[command(hide = true)]
    Rebuild,

    /// Seed memory from on-disk artifacts (agents, knowledge, ...)
    Seed {
        #[command(subcommand)]
        command: MemorySeedCommands,
    },

    /// Search knowledge entries
    Search {
        /// Search query
        query: String,

        #[command(flatten)]
        filter: EntryFilter,

        /// Use semantic (vector) search instead of keyword search
        #[arg(long)]
        semantic: bool,

        /// Activate returned results (mark as intentionally consumed, resets decay clock)
        #[arg(long)]
        activate: bool,
    },

    /// List entries by category
    List {
        #[command(flatten)]
        filter: EntryFilter,
    },

    /// Show a specific entry
    Show {
        /// Entry ID
        id: String,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Output only the body content (for piping)
        #[arg(long)]
        content_only: bool,

        /// With --json, drop the `embedding` vector from the output (emits
        /// `"embedding": null`, same shape as a never-embedded entry). Has no
        /// effect without --json (Issue #438).
        #[arg(long)]
        omit_embedding: bool,
    },

    /// Show index statistics
    Stats {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Show graph health vitality percentages (embedding coverage, anchor coverage, stale high-res entries)
    Health {
        /// Output as JSON (default format for dashboard consumers)
        #[arg(long)]
        json: bool,
    },

    /// Show per-week entry growth over the last 8 weeks as a JSON array
    Growth {
        /// Output as JSON array of 8 integers (oldest to newest)
        #[arg(long)]
        json: bool,
    },

    /// List open threads (category:thread entries with state="open" or no state)
    OpenThreads {
        /// Output as JSON array (required for dashboard consumers)
        #[arg(long)]
        json: bool,
    },

    /// Delete an entry from the index
    Delete {
        /// Entry ID to delete
        id: String,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// [Removed] Import entries from JSONL file. Use `mx memory seed knowledge` instead.
    ///
    /// TODO(legacy-state-cleanup): remove stub after one release cycle.
    #[command(hide = true)]
    Import {
        /// Path to JSONL file
        path: Option<String>,
    },

    /// Add a new entry directly to the database
    Add {
        /// Category name (run 'mx memory categories list' to see available categories)
        /// When --type is provided, category is auto-determined from fact type routing
        #[arg(long, required_unless_present = "type")]
        category: Option<String>,

        /// Entry title (auto-generated from content when --type is provided)
        #[arg(short, long, required_unless_present = "type")]
        title: Option<String>,

        /// Content inline
        #[arg(long, conflicts_with = "file")]
        content: Option<String>,

        /// Content from file
        #[arg(
            short,
            long,
            visible_alias = "content-file",
            conflicts_with = "content"
        )]
        file: Option<String>,

        /// Comma-separated tags
        #[arg(long)]
        tags: Option<String>,

        /// Applicability contexts (comma-separated)
        #[arg(short = 'a', long)]
        applicability: Option<String>,

        /// Source project ID
        #[arg(short, long)]
        project: Option<String>,

        /// Source agent ID (defaults to MX_CURRENT_AGENT env var)
        #[arg(long)]
        source_agent: Option<String>,

        /// Source type (manual, ram, cache, agent_session)
        #[arg(long, default_value = "manual")]
        source_type: String,

        /// Entry type (primary, summary, synthesis)
        #[arg(long, default_value = "primary")]
        entry_type: String,

        /// Session ID (for regular entries)
        #[arg(long)]
        session_id: Option<String>,

        /// Mark as ephemeral
        #[arg(long)]
        ephemeral: bool,

        /// Domain/subdomain path
        #[arg(short, long)]
        domain: Option<String>,

        /// Content type (text, code, config, data, binary)
        #[arg(long, default_value = "text")]
        content_type: String,

        /// Mark as private (only visible to owner) - shorthand for --visibility private
        #[arg(long, conflicts_with = "visibility")]
        private: bool,

        /// Set visibility (public or private)
        #[arg(long, conflicts_with = "private")]
        visibility: Option<String>,

        /// Explicit owner (defaults to source_agent or MX_CURRENT_AGENT if private)
        #[arg(long)]
        owner: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Resonance level (1-10, or higher for transcendent)
        #[arg(long)]
        resonance: Option<i32>,

        /// Resonance type (foundational, transformative, relational, operational, ephemeral, session)
        #[arg(long)]
        resonance_type: Option<String>,

        /// Wake phrase: a cue the title is meant to evoke
        #[arg(long)]
        wake_phrase: Option<String>,

        /// Multiple wake phrases (comma-separated, for ritual variety)
        #[arg(long)]
        wake_phrases: Option<String>,

        /// Custom wake order (lower = earlier in sequence)
        #[arg(long)]
        wake_order: Option<i32>,

        /// Triggers (comma-separated phrases that surface this memory; Issue #246)
        #[arg(long)]
        triggers: Option<String>,

        /// Anchors (comma-separated bloom IDs this connects to)
        #[arg(long)]
        anchors: Option<String>,

        /// Fact type for ephemeral knowledge (decision, insight, person, quote, thread_opened, commitment, thread_closed)
        /// Routes to appropriate category and sets resonance_type=ephemeral
        #[arg(long = "type")]
        r#type: Option<String>,

        /// Session to link fact to via EXTRACTED_FROM relationship (requires --type)
        #[arg(long, requires = "type")]
        session: Option<String>,

        /// Thread ID for thread_closed operations (requires --type=thread_closed)
        #[arg(long, requires = "type")]
        thread_id: Option<String>,

        /// Skip automatic anchor generation
        #[arg(long)]
        no_auto_anchor: bool,

        /// Skip synchronous embedding generation on write
        #[arg(long)]
        no_embed: bool,

        /// Write through even if an identical (same session, same owner)
        /// entry already exists this session. Without this flag, a
        /// recased/repunctuated near-duplicate is skipped (exit 0) rather
        /// than written -- this is a deliberate override for an intentional
        /// re-add, not "permission" for an accidental one.
        ///
        /// Caveat: entry ids are derived from path/title (`generate_id`), so
        /// a byte-identical re-add with this flag set overwrites the SAME
        /// row in place (new `updated_at`, same id) rather than creating a
        /// second entry -- this only produces a genuinely distinct row for a
        /// recased/reworded near-duplicate, not an exact repeat. Vary the
        /// title if you need a second row for identical content.
        #[arg(long)]
        allow_duplicate: bool,
    },

    /// Update an existing entry in the database
    Update {
        /// Entry ID to update
        id: String,

        /// Update title
        #[arg(short, long)]
        title: Option<String>,

        /// Replace content inline (full replacement)
        #[arg(long, conflicts_with_all = ["file", "append_content", "append_file", "prepend_content", "prepend_file", "find"])]
        content: Option<String>,

        /// Replace content from file (full replacement)
        #[arg(short, long, visible_alias = "content-file", conflicts_with_all = ["content", "append_content", "append_file", "prepend_content", "prepend_file", "find"])]
        file: Option<String>,

        /// Append text to end of existing content
        #[arg(long, conflicts_with_all = ["content", "file", "append_file", "prepend_content", "prepend_file", "find"])]
        append_content: Option<String>,

        /// Append content from file to end of existing content
        #[arg(long, conflicts_with_all = ["content", "file", "append_content", "prepend_content", "prepend_file", "find"])]
        append_file: Option<String>,

        /// Prepend text to start of existing content
        #[arg(long, conflicts_with_all = ["content", "file", "append_content", "append_file", "prepend_file", "find"])]
        prepend_content: Option<String>,

        /// Prepend content from file to start of existing content
        #[arg(long, conflicts_with_all = ["content", "file", "append_content", "append_file", "prepend_content", "find"])]
        prepend_file: Option<String>,

        /// Find text in content (requires --replace)
        #[arg(long, requires = "replace", conflicts_with_all = ["content", "file", "append_content", "append_file", "prepend_content", "prepend_file"])]
        find: Option<String>,

        /// Replace text found by --find
        #[arg(long, requires = "find")]
        replace: Option<String>,

        /// Replace all occurrences (with --find/--replace)
        #[arg(long, requires = "find")]
        replace_all: bool,

        /// Replace only the Nth occurrence (1-indexed, with --find/--replace)
        #[arg(long, requires = "find", conflicts_with = "replace_all")]
        nth: Option<usize>,

        /// Update category
        #[arg(long)]
        category: Option<String>,

        /// Update tags (comma-separated, replaces all)
        #[arg(long, conflicts_with_all = ["add_tag", "remove_tag"])]
        tags: Option<String>,

        /// Add a single tag to existing tags
        #[arg(long, conflicts_with = "tags")]
        add_tag: Option<String>,

        /// Remove a specific tag
        #[arg(long, conflicts_with = "tags")]
        remove_tag: Option<String>,

        /// Update applicability (comma-separated, replaces all)
        #[arg(short = 'a', long)]
        applicability: Option<String>,

        /// Update content type
        #[arg(long)]
        content_type: Option<String>,

        /// Update resonance level (1-10, or higher for transcendent)
        #[arg(long)]
        resonance: Option<i32>,

        /// Update resonance type (foundational, transformative, relational, operational, ephemeral, session)
        #[arg(long)]
        resonance_type: Option<String>,

        /// Update anchors (comma-separated bloom IDs, replaces all)
        #[arg(long, conflicts_with_all = ["add_anchor", "remove_anchor"])]
        anchors: Option<String>,

        /// Add a single anchor to existing anchors
        #[arg(long, conflicts_with = "anchors")]
        add_anchor: Option<String>,

        /// Remove a specific anchor
        #[arg(long, conflicts_with = "anchors")]
        remove_anchor: Option<String>,

        /// Update wake phrase: a cue the title is meant to evoke
        #[arg(long)]
        wake_phrase: Option<String>,

        /// Update multiple wake phrases (comma-separated, replaces all)
        #[arg(long)]
        wake_phrases: Option<String>,

        /// Add a single wake phrase to existing phrases
        #[arg(long, conflicts_with = "wake_phrases")]
        add_wake_phrase: Option<String>,

        /// Remove a specific wake phrase
        #[arg(long, conflicts_with = "wake_phrases")]
        remove_wake_phrase: Option<String>,

        /// Update triggers (comma-separated, replaces all; Issue #246)
        #[arg(long, conflicts_with_all = ["add_trigger", "remove_trigger"])]
        triggers: Option<String>,

        /// Add a single trigger to existing triggers
        #[arg(long, conflicts_with = "triggers")]
        add_trigger: Option<String>,

        /// Remove a specific trigger
        #[arg(long, conflicts_with = "triggers")]
        remove_trigger: Option<String>,

        /// Update wake order (use '-' to clear)
        #[arg(long)]
        wake_order: Option<String>,

        /// Mark as private (shorthand for --visibility private)
        #[arg(long, conflicts_with = "visibility")]
        private: bool,

        /// Change visibility (public or private)
        #[arg(long, conflicts_with = "private")]
        visibility: Option<String>,

        /// Update owner (only valid when visibility is private)
        #[arg(long)]
        owner: Option<String>,

        /// Update session ID (for retrofitting entries written with wrong or missing session linkage)
        #[arg(long)]
        session_id: Option<String>,

        /// Force dangerous visibility changes (e.g., making blooms public)
        #[arg(long)]
        force: bool,

        /// Skip automatic anchor generation
        #[arg(long)]
        no_auto_anchor: bool,

        /// Skip synchronous embedding generation on write
        #[arg(long)]
        no_embed: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Edit content by finding and replacing text (shortcut for: update <id> --find ... --replace ...)
    Edit {
        /// Entry ID to edit
        id: String,

        /// Text to find in the content
        #[arg(long, visible_alias = "old")]
        find: String,

        /// Replacement text
        #[arg(long, visible_alias = "new")]
        replace: String,

        /// Replace all occurrences (default: error if multiple matches)
        #[arg(long)]
        replace_all: bool,

        /// Replace only the Nth occurrence (1-indexed)
        #[arg(long, conflicts_with = "replace_all")]
        nth: Option<usize>,

        /// Skip automatic anchor generation
        #[arg(long)]
        no_auto_anchor: bool,

        /// Skip synchronous embedding generation on write
        #[arg(long)]
        no_embed: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Append content to the end of an entry's body (shortcut for: update <id> --append-content ...)
    Append {
        /// Entry ID to append to
        id: String,

        /// Content to append (omit to read from stdin)
        #[arg(long, conflicts_with = "file")]
        content: Option<String>,

        /// Read content to append from file
        #[arg(
            short,
            long,
            visible_alias = "content-file",
            conflicts_with = "content"
        )]
        file: Option<String>,

        /// Skip automatic anchor generation
        #[arg(long)]
        no_auto_anchor: bool,

        /// Skip synchronous embedding generation on write
        #[arg(long)]
        no_embed: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Prepend content to the start of an entry's body (shortcut for: update <id> --prepend-content ...)
    Prepend {
        /// Entry ID to prepend to
        id: String,

        /// Content to prepend (omit to read from stdin)
        #[arg(long, conflicts_with = "file")]
        content: Option<String>,

        /// Read content to prepend from file
        #[arg(
            short,
            long,
            visible_alias = "content-file",
            conflicts_with = "content"
        )]
        file: Option<String>,

        /// Skip automatic anchor generation
        #[arg(long)]
        no_auto_anchor: bool,

        /// Skip synchronous embedding generation on write
        #[arg(long)]
        no_embed: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Restore entry content from a backup
    Restore {
        /// Entry ID to restore
        id: String,

        /// List available backups instead of restoring
        #[arg(long)]
        list: bool,

        /// Skip automatic anchor generation
        #[arg(long)]
        no_auto_anchor: bool,

        /// Skip synchronous embedding generation on write
        #[arg(long)]
        no_embed: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Add multiple entries in a single invocation from a JSONL file or stdin.
    ///
    /// Each line of input must be a JSON object whose fields match the `mx
    /// memory add` arguments (category, title, content, tags, source_agent,
    /// etc.). The store is opened ONCE and the embedding model is loaded ONCE
    /// for the whole batch, amortizing the ~435 MB cold-load across all
    /// entries. Malformed lines are skipped and reported; one bad entry does
    /// not abort the rest (partial-success semantics). Exits non-zero when any
    /// entry failed.
    ///
    /// Example (stdin):
    ///   printf '{"category":"insight","title":"T1","content":"C1","source_agent":"soren"}\n...' \
    ///     | mx memory add-batch
    ///
    /// Example (file):
    ///   mx memory add-batch --file entries.jsonl
    AddBatch {
        /// Path to a JSONL file (one JSON object per line). If omitted, reads
        /// from stdin. Use --file when piping through a sudo wrapper that may
        /// consume stdin.
        #[arg(short, long)]
        file: Option<String>,

        /// Skip synchronous embedding generation for the whole batch.
        /// Defers embedding to the next `mx memory embed --all` run (e.g. a
        /// nightly cron). Keyword and tag search are unaffected; only
        /// `--semantic` search misses uembedded entries.
        #[arg(long)]
        no_embed: bool,
    },

    /// Generate embedding for a knowledge entry
    Embed {
        /// Entry ID to embed (not used with --all)
        #[arg(required_unless_present = "all")]
        id: Option<String>,

        /// Embed all knowledge entries
        #[arg(short, long)]
        all: bool,

        /// Only re-embed entries whose embedding text exceeds N tokens (use with --all).
        /// Entries at or below the threshold are skipped entirely.
        /// Useful for selectively re-embedding long entries that were previously
        /// truncated at a smaller token limit (e.g., 512).
        #[arg(long, requires = "all")]
        long_only: Option<usize>,
    },

    /// Automatically add anchors based on embedding similarity.
    ///
    /// Also re-evaluates existing anchors: any anchor whose similarity has
    /// fallen below the threshold or risen above the near-duplicate ceiling
    /// (0.95) is pruned. This keeps the anchor graph self-cleaning.
    ///
    /// Use --fill to only process entries that have zero existing anchors,
    /// filling the gaps without touching already-anchored entries.
    AutoAnchor {
        /// Entry ID to process (omit to process all entries with embeddings)
        id: Option<String>,

        /// Minimum cosine similarity threshold (0.0-1.0)
        #[arg(long, default_value = "0.75")]
        threshold: f32,

        /// Maximum anchors to add per entry
        #[arg(long, default_value = "5")]
        max_anchors: usize,

        /// Preview changes without writing
        #[arg(long)]
        dry_run: bool,

        /// Show similarity scores in output
        #[arg(long)]
        detailed: bool,

        /// Only process entries with no existing anchors
        #[arg(long)]
        fill: bool,
    },

    /// Manage agents registry
    Agents {
        #[command(subcommand)]
        command: AgentsCommands,
    },

    /// Export knowledge database
    Export {
        /// Output format (md, jsonl, csv)
        #[arg(short, long, default_value = "md")]
        format: String,

        /// Output directory for md format (defaults to ./memory-export), or file for jsonl/csv (defaults to stdout)
        #[arg(short, long)]
        output: Option<String>,
    },

    /// Manage projects
    Projects {
        #[command(subcommand)]
        command: ProjectsCommands,
    },

    /// Manage applicability types
    Applicability {
        #[command(subcommand)]
        command: ApplicabilityCommands,
    },

    /// Manage sessions
    Sessions {
        #[command(subcommand)]
        command: SessionsCommands,
    },

    /// Manage categories
    Categories {
        #[command(subcommand)]
        command: CategoriesCommands,
    },

    /// Query tags used in memory entries
    Tags {
        #[command(subcommand)]
        command: TagsCommands,
    },

    /// Manage source types
    SourceTypes {
        #[command(subcommand)]
        command: SourceTypesCommands,
    },

    /// Manage entry types
    EntryTypes {
        #[command(subcommand)]
        command: EntryTypesCommands,
    },

    /// Manage session types
    SessionTypes {
        #[command(subcommand)]
        command: SessionTypesCommands,
    },

    /// Manage relationship types
    RelationshipTypes {
        #[command(subcommand)]
        command: RelationshipTypesCommands,
    },

    /// Manage relationships between knowledge entries
    Relationships {
        #[command(subcommand)]
        command: RelationshipsCommands,
    },

    /// Manage content types
    ContentTypes {
        #[command(subcommand)]
        command: ContentTypesCommands,
    },

    /// Wake up with resonant identity cascade
    Wake {
        /// Number of blooms to return (default: 20)
        ///
        /// Optional rather than defaulted so `conflicts_with` can tell an
        /// explicit value from an absent one: a wake-set flag on a `--respond`
        /// call is a mistake, and clap treats a defaulted argument as present.
        #[arg(short, long, conflicts_with = "respond")]
        limit: Option<usize>,

        /// Minimum resonance threshold - get ALL blooms >= this value (overrides --limit)
        ///
        /// NOTE (#404): `wake` filters on the *raw* stored resonance value,
        /// whereas `list`/`search --min-resonance` filter on the time-decayed
        /// *effective* resonance. The same threshold can thus admit an entry
        /// here that `list`/`search` would exclude after decay. Intentional for
        /// now; a `--resonance-basis raw|decayed` flag in #404 will make the
        /// basis explicit.
        #[arg(long, conflicts_with = "respond")]
        min_resonance: Option<i32>,

        /// Include memories activated in last N days (default: 7)
        #[arg(short, long, conflicts_with = "respond")]
        days: Option<i64>,

        /// Don't update activation counts
        #[arg(long, conflicts_with = "respond")]
        no_activate: bool,

        /// Start token-based wake ritual (returns first bloom and session token)
        #[arg(long)]
        begin: bool,

        /// Bloom ID for --respond
        #[arg(long)]
        bloom_id: Option<String>,

        /// Submit your one guess for this bloom (2000 characters maximum)
        #[arg(long, conflicts_with = "begin", allow_hyphen_values = true)]
        respond: Option<String>,

        /// Session token for chained ritual (required with --respond)
        #[arg(long)]
        session: Option<String>,

        /// Wake number recorded on every guess row. mx keeps no counter of its
        /// own; rows written without it are still reachable by bloom and date.
        /// Must be positive. Refused when another ritual already logged guesses
        /// under it, unless --force-wake.
        #[arg(long, requires = "begin")]
        wake: Option<i64>,

        /// Begin a ritual under a --wake number that already has guesses logged
        /// by another ritual session
        #[arg(long, requires = "wake")]
        force_wake: bool,

        /// Model identifier recorded on every guess row (e.g. the model that
        /// answers the ritual). mx has no way to discover it.
        #[arg(long, requires = "begin")]
        model: Option<String>,

        /// Include entries tagged `archive` or `wake-exclude`, which are kept
        /// out of the wake set by default
        #[arg(long, conflicts_with = "respond")]
        include_excluded: bool,
    },

    /// Score and read the wake ritual's guess log
    ///
    /// `score` prints counts only. The read commands (`report`, `bloom`,
    /// `wake`) print only to a terminal; anywhere else they need --out FILE.
    WakeLog {
        #[command(subcommand)]
        command: WakeLogCommands,
    },

    /// List recent ephemeral facts with decay
    Recent {
        /// Number of days to look back
        #[arg(long, default_value = "10")]
        days: i32,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Output format (text, json) [deprecated: use --json]
        #[arg(long, default_value = "text", hide = true)]
        format: String,

        /// Filter by resonance type (e.g., ephemeral). When omitted without --all-types, defaults to ephemeral only.
        #[arg(long)]
        resonance_type: Option<String>,

        /// Surface all resonance types (blooms, patterns, insights, decisions, ephemeral, etc.)
        /// instead of ephemeral-only. Can be combined with --resonance-type to filter within
        /// the broader set.
        #[arg(long)]
        all_types: bool,

        /// Sort order: "chronological" (default) or "resonance" (highest first)
        #[arg(long, value_enum, default_value_t = RecentSortOrder::Chronological)]
        sort: RecentSortOrder,

        /// Maximum number of results
        #[arg(long, default_value = "100")]
        limit: usize,
    },

    /// Fetch facts for the wake ritual (resonance >= 3, all types, sorted by resonance)
    WakeFetch {
        /// Number of days to look back
        #[arg(long, default_value = "15")]
        days: i32,

        /// Maximum number of results
        #[arg(long, default_value = "100")]
        limit: usize,

        /// Exclude entries whose tags prefix-match any of these comma-separated values.
        /// E.g. --exclude-tags 'project/' drops every entry tagged project/<anything>.
        /// Specify once; comma-separate multiple prefixes: --exclude-tags 'project/,foo/'.
        /// Repeating the flag is a parse error.
        #[arg(long, value_name = "PREFIXES")]
        exclude_tags: Option<String>,
    },

    /// List facts extracted from a specific session
    ForSession {
        /// Session ID (with or without kn- prefix)
        session_id: String,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Output format (text, json) [deprecated: use --json]
        #[arg(long, default_value = "text", hide = true)]
        format: String,
    },

    /// Get the session a fact was extracted from
    FactSession {
        /// Fact ID (with or without kn- prefix)
        fact_id: String,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Output format (text, json) [deprecated: use --json]
        #[arg(long, default_value = "text", hide = true)]
        format: String,
    },

    /// Sweep ghost anchor references pointing to deleted nodes
    ///
    /// Scans all entries with non-empty anchor lists. For each anchor ID,
    /// checks whether the target entry still exists. Ghost references (pointing
    /// to deleted or missing entries) are removed from the source entry.
    ///
    /// Always run with --dry-run first to preview what will be changed.
    SweepGhosts {
        /// Report what would be cleaned without modifying anything
        #[arg(long)]
        dry_run: bool,

        /// Output as JSON (useful for programmatic processing)
        #[arg(long)]
        json: bool,
    },

    /// Reinforce a knowledge entry (increment resonance, update last_activated, increment activation_count)
    Reinforce {
        /// Entry ID to reinforce
        id: String,

        /// Amount to increase resonance by (default: 1)
        #[arg(long, default_value = "1")]
        amount: i32,

        /// Maximum resonance cap (default: 10)
        #[arg(long, default_value = "10")]
        cap: i32,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Output format (text, json) [deprecated: use --json]
        #[arg(long, default_value = "text", hide = true)]
        format: String,
    },
}

#[derive(Subcommand)]
pub enum GithubCommands {
    /// Clean up GitHub issues and discussions
    Cleanup {
        /// Repository (owner/repo format)
        repo: String,

        /// Issue numbers to close (comma-separated)
        #[arg(long)]
        issues: Option<String>,

        /// Discussion numbers to delete (comma-separated)
        #[arg(long)]
        discussions: Option<String>,

        /// Dry run - show what would be done
        #[arg(long)]
        dry_run: bool,
    },

    /// Post comments to issues or discussions
    Comment {
        #[command(subcommand)]
        command: CommentCommands,
    },
}

#[derive(Subcommand)]
pub enum CommentCommands {
    /// Post comment to an issue
    Issue {
        /// Repository (owner/repo format)
        repo: String,

        /// Issue number
        number: u64,

        /// Comment message
        message: String,

        /// Identity signature (e.g., "smith", "neo")
        #[arg(long)]
        identity: Option<String>,
    },

    /// Post comment to a discussion
    Discussion {
        /// Repository (owner/repo format)
        repo: String,

        /// Discussion number
        number: u64,

        /// Comment message
        message: String,

        /// Identity signature (e.g., "smith", "neo")
        #[arg(long)]
        identity: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum SessionCommands {
    /// Export a Claude session as markdown.
    ///
    /// DEPRECATED: use `mx codex export` instead. This subcommand is now
    /// a thin alias that forwards into the codex export pipeline and
    /// will be removed in a future release. The new command supports
    /// filtering by --session, --project, --date, multiple output
    /// formats (markdown / json / both), and inlines sub-agent
    /// transcripts by default.
    Export {
        /// Path to session JSONL file (defaults to most recent non-agent session).
        ///
        /// DEPRECATED: when set, the file stem (the session UUID) is
        /// extracted and routed to `mx codex export --session <uuid>`.
        path: Option<String>,

        /// Output file (defaults to stdout).
        #[arg(short, long)]
        output: Option<String>,
    },
}

/// Shared fields for `mx codex archive` and its deprecated `save` alias.
/// Extracted so both CLI variants use the same definition and neither can
/// drift out of sync with the other.
#[derive(Debug, Clone, clap::Args)]
pub struct ArchiveArgs {
    /// Path to session JSONL file (defaults to most recent non-agent session)
    #[arg(conflicts_with_all = ["all", "backfill"])]
    pub path: Option<String>,

    /// Archive all unarchived sessions
    #[arg(long, conflicts_with_all = ["backfill"])]
    pub all: bool,

    /// Save only conversation.md + manifest.json + images (no JSONL, no agent files)
    #[arg(long)]
    pub clean: bool,

    /// Include agent sub-session conversations in clean transcript.
    ///
    /// Requires `subagents` in `--include` (the default; if you pass
    /// `--include none` or any value without `subagents`, this flag
    /// will error at parse time rather than silently no-op).
    #[arg(long, requires = "clean")]
    pub include_agents: bool,

    /// Comma-separated list of optional source artifacts to capture.
    ///
    /// Recognized: `subagents`, `mcp`, `tool-output`, `history`, `all`,
    /// `none`. Today's default behavior corresponds to `--include
    /// subagents`. The other tokens enable forthcoming source walkers
    /// (MCP server logs, /tmp tool outputs, history.jsonl slice).
    ///
    /// Note: this flag governs which source files are *captured* into
    /// the archive sidecars. The separate `--include-agents` flag
    /// controls whether subagent transcripts are folded into the
    /// `conversation.md` rendering when `--clean` is set.
    #[arg(long, default_value = "subagents")]
    pub include: String,

    /// Ingest the legacy wonka vault snapshots into the codex.
    ///
    /// Walks every `session-*` snapshot under the supplied path
    /// (defaults to `~/.wonka/vault/archives/`) and feeds each
    /// session JSONL through the regular archive pipeline.
    /// Idempotent: re-running on the same vault produces the same
    /// codex state.
    ///
    /// Mutually exclusive with `--all` and the positional `[PATH]`.
    /// `--include` and `--clean` still apply (they govern what the
    /// per-session pipeline captures).
    #[arg(
        long,
        value_name = "VAULT_PATH",
        num_args = 0..=1,
        default_missing_value = "",
        conflicts_with_all = ["all", "path"],
    )]
    pub backfill: Option<String>,
}

#[derive(Subcommand)]
pub enum CodexCommands {
    /// Archive current session to permanent storage
    Archive {
        #[command(flatten)]
        args: ArchiveArgs,
    },

    /// Deprecated alias for `mx codex archive`. Use `archive` instead.
    #[command(hide = true)]
    Save {
        #[command(flatten)]
        args: ArchiveArgs,
    },

    /// Export an archived session as Markdown or structured JSON.
    ///
    /// The default with no flags is "the most recent codex session, as
    /// markdown to stdout, with sub-agent transcripts inlined and
    /// everything else stripped." Selectors are mutually exclusive: at
    /// most one of `--session`, `--project`, `--date` may be passed.
    Export {
        /// Session UUID (full or unique prefix).
        #[arg(long, group = "selector")]
        session: Option<String>,

        /// Project to filter by: absolute path, raw cwd-encoded slug
        /// (`-home-charlie-...`), or basename (`mx`). Ambiguous basenames
        /// list every colliding absolute path and exit non-zero.
        #[arg(long, group = "selector")]
        project: Option<String>,

        /// Date selector. Accepts `YYYY-MM-DD`, `YYYY-MM-DD..YYYY-MM-DD`,
        /// or `YYYY-MM`.
        #[arg(long, group = "selector")]
        date: Option<String>,

        /// Output format. `markdown` (default), `json`, or `both`.
        ///
        /// `both` requires `--output`: JSON is written to the supplied
        /// path and markdown is written to a sibling sidecar file
        /// (`<out>.json` + `<out>.md`, with the operator-supplied
        /// extension preserved if it's already `.json` or `.md`).
        #[arg(long, default_value = "markdown")]
        format: String,

        /// Comma-separated list of optional content to render. Default:
        /// `subagents`. Recognized: `subagents`, `tools`,
        /// `system-reminders`, `mcp`, `tool-output`, `history`, `all`,
        /// `none`.
        #[arg(long, default_value = "subagents")]
        include: String,

        /// Run `mx codex archive --all` before exporting and skip the
        /// unarchived-data warning. Useful when you know live
        /// `~/.claude/projects/` data hasn't been ingested yet.
        #[arg(long)]
        archive_first: bool,

        /// Output file path. Default: stdout (markdown / json).
        /// Required when `--format both` (writes `<out>.json` and
        /// `<out>.md` sidecar files).
        #[arg(short, long)]
        output: Option<String>,
    },

    /// List archived sessions
    List {
        /// Show all archives including incremental saves
        #[arg(long)]
        all: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Read an archived session
    Read {
        /// Archive ID (short UUID from list)
        id: String,

        /// Display in human-readable format
        #[arg(long)]
        human: bool,

        /// Include agent transcripts
        #[arg(long)]
        agents: bool,

        /// Filter lines matching pattern
        #[arg(long)]
        grep: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Read the clean markdown transcript (conversation.md)
        #[arg(long, conflicts_with = "human")]
        clean: bool,
    },

    /// Search all archives for a pattern
    Search {
        /// Pattern to search for
        pattern: String,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Migrate v1 archives to v2 (extract images to files)
    Migrate {
        /// Show what would be migrated without doing it
        #[arg(long)]
        dry_run: bool,

        /// Show detailed progress
        #[arg(long)]
        detailed: bool,

        /// Generate conversation.md for archives that have session.jsonl but no clean transcript
        #[arg(long)]
        clean: bool,

        /// Include agent sub-session conversations in clean transcript
        #[arg(long, requires = "clean")]
        include_agents: bool,
    },
}

#[derive(Subcommand)]
pub enum MemorySeedCommands {
    /// Seed agents from markdown files with YAML frontmatter
    ///
    /// Default location: `$MX_HOME/memory/seed/agents/`.
    /// Soft fallback: `$MX_HOME/agents/` (legacy) -- emits stderr warning.
    /// TODO(memory-seed-agents-migration): remove fallback after one release cycle.
    Agents {
        /// Path to agents directory (defaults to $MX_HOME/memory/seed/agents/)
        #[arg(short, long)]
        path: Option<String>,
    },

    /// Seed knowledge from JSONL files
    ///
    /// With no path: scans `$MX_HOME/memory/seed/knowledge/*.jsonl` and
    /// imports every file. With a path: imports just that file.
    /// Soft fallback: `$MX_HOME/memory/index.jsonl` (legacy) -- emits stderr warning.
    /// TODO(memory-seed-knowledge-migration): remove fallback after one release cycle.
    Knowledge {
        /// Path to a single .jsonl file (omit to scan the seed dir)
        path: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum AgentsCommands {
    /// List all agents
    List {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Add a new agent
    Add {
        /// Agent ID (e.g., smith, neo, trinity)
        id: String,

        /// Agent description
        #[arg(short, long)]
        description: String,

        /// Agent domain/responsibility
        #[arg(short = 'D', long)]
        domain: String,
    },

    /// Show agent details
    Show {
        /// Agent ID
        id: String,
    },

    /// Seed agents from markdown files with YAML frontmatter
    ///
    /// Removed in favor of `mx memory seed agents`. This stub remains
    /// only so misuse prints a helpful pointer.
    /// TODO(legacy-state-cleanup): remove after one release cycle.
    #[command(hide = true)]
    Seed {
        /// Path to agents directory (defaults to $MX_HOME/memory/seed/agents/)
        #[arg(short, long)]
        path: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum ProjectsCommands {
    /// List all projects
    List {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Add a new project
    Add {
        /// Unique project identifier
        #[arg(long)]
        id: String,
        /// Human-readable project name
        #[arg(long)]
        name: String,
        /// Local filesystem path to the project
        #[arg(long)]
        path: Option<String>,
        /// Git repository URL (e.g., owner/repo)
        #[arg(long)]
        repo_url: Option<String>,
        /// Project description
        #[arg(long)]
        description: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum ApplicabilityCommands {
    /// List all applicability types
    List,
    /// Add a new applicability type
    Add {
        /// Unique identifier for the applicability type
        #[arg(long)]
        id: String,
        /// Description of when this applicability applies
        #[arg(long)]
        description: String,
        /// Scope constraint (e.g., project, global)
        #[arg(long)]
        scope: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum SessionsCommands {
    /// List sessions
    List {
        /// Filter by project ID
        #[arg(long)]
        project: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Create a new session
    Create {
        /// Session type (e.g., development, review, exploration)
        #[arg(long)]
        session_type: String,
        /// Associated project ID
        #[arg(long)]
        project: Option<String>,
    },
    /// Close a session
    Close {
        /// Session ID to close
        #[arg(long)]
        id: String,
    },
}

#[derive(Subcommand)]
pub enum CategoriesCommands {
    /// List all categories
    List {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Add a new category
    Add {
        /// Category ID (lowercase, no spaces)
        id: String,
        /// Description of the category
        description: String,
    },
    /// Remove a category (only if unused)
    Remove {
        /// Category ID to remove
        id: String,
    },
}

#[derive(Subcommand)]
pub enum TagsCommands {
    /// List all tags (optionally filter by category)
    List {
        /// Filter to tags used in a specific category
        #[arg(long)]
        category: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum SourceTypesCommands {
    /// List all source types
    List {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum EntryTypesCommands {
    /// List all entry types
    List {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum SessionTypesCommands {
    /// List all session types
    List {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum RelationshipTypesCommands {
    /// List all relationship types
    List {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
}

/// `mx memory wake-log`. The three read commands refuse when stdout is not a
/// terminal unless --out FILE is given: a model's shell tool is not a
/// terminal, and the scores must never reach the model that made the guesses.
#[derive(Subcommand)]
pub enum WakeLogCommands {
    /// Score every pending guess row of the calling agent. Loads the embedding
    /// model once, and not at all when nothing is pending. Prints only
    /// {"status","rows","skipped"}
    Score,

    /// Bucket counts and both axes for one ritual (terminal only, or --out)
    #[command(after_help = crate::wake_log::GOODHART_TEXT)]
    Report {
        /// Wake number to report (default: the most recent wake with scored rows)
        #[arg(long)]
        wake: Option<i64>,

        /// Write to FILE instead of the terminal (.json for JSON, else text);
        /// prints only the path
        #[arg(long, value_name = "FILE")]
        out: Option<std::path::PathBuf>,
    },

    /// One entry's guesses across rituals, newest first (terminal only, or --out)
    Bloom {
        /// Entry ID
        id: String,

        /// Maximum number of rows
        #[arg(long, default_value = "20")]
        limit: usize,

        /// Write to FILE instead of the terminal (.json for JSON, else text);
        /// prints only the path
        #[arg(long, value_name = "FILE")]
        out: Option<std::path::PathBuf>,
    },

    /// Every row of one ritual in sequence order (terminal only, or --out)
    Wake {
        /// Wake number
        #[arg(value_name = "N")]
        wake: i64,

        /// Write to FILE instead of the terminal (.json for JSON, else text);
        /// prints only the path
        #[arg(long, value_name = "FILE")]
        out: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand)]
pub enum RelationshipsCommands {
    /// List all relationships for an entry
    List {
        /// Entry ID
        id: String,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Add a relationship between two entries
    Add {
        /// Source entry ID
        #[arg(long)]
        from: String,

        /// Target entry ID
        #[arg(long)]
        to: String,

        /// Relationship type (related, supersedes, extends, implements, contradicts)
        #[arg(long)]
        r#type: String,

        /// Skip automatic reinforcement of the target entry
        #[arg(long)]
        no_reinforce: bool,
    },

    /// Delete a relationship
    Delete {
        /// Relationship ID
        id: String,
    },
}

#[derive(Subcommand)]
pub enum ContentTypesCommands {
    /// List all content types
    List {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Key type for `kv push --create`.
#[derive(Clone, Debug, ValueEnum)]
pub enum CreateType {
    /// History (append-only, timestamped)
    History,
    /// List (push/pop, ordered)
    List,
}

/// All five schema value types, for `kv schema add --type`.
#[derive(Clone, Debug, ValueEnum)]
pub enum SchemaType {
    /// Counter (integer, optional min/max clamp)
    Counter,
    /// History (append-only, timestamped)
    History,
    /// State (named string fields)
    State,
    /// String (single scalar value)
    String,
    /// List (push/pop, ordered)
    List,
}

/// Output format for `kv dump`.
#[derive(Clone, Debug, ValueEnum)]
pub enum DumpFormat {
    /// JSON (default)
    Json,
    /// Compact key=value format
    Compact,
}

/// Time-range filters for kv `last`, `search`, `count`, and `random` subcommands.
///
/// All flags are mutually exclusive: `--day`, `--month`, `--week`, `--since`
/// conflict with each other and with `--from`/`--to`.
#[derive(Args, Clone, Default, Debug)]
pub struct TimeRangeArgs {
    /// Filter by specific day (YYYY-MM-DD, UTC)
    #[arg(long, conflicts_with_all = ["month", "week", "range_from", "range_to", "since"])]
    pub day: Option<String>,

    /// Filter by month (YYYY-MM, UTC)
    #[arg(long, conflicts_with_all = ["day", "week", "range_from", "range_to", "since"])]
    pub month: Option<String>,

    /// Filter by ISO week (YYYY-Www, e.g. 2026-W17)
    #[arg(long, conflicts_with_all = ["day", "month", "range_from", "range_to", "since"])]
    pub week: Option<String>,

    /// Start of date range, inclusive (YYYY-MM-DD, UTC)
    #[arg(long = "from", conflicts_with_all = ["day", "month", "week", "since"])]
    pub range_from: Option<String>,

    /// End of date range, inclusive (YYYY-MM-DD, UTC)
    #[arg(long = "to", conflicts_with_all = ["day", "month", "week", "since"])]
    pub range_to: Option<String>,

    /// Filter entries since a relative time (e.g. 30d, 1w, 2h) or ISO-8601 timestamp
    #[arg(long, conflicts_with_all = ["day", "month", "week", "range_from", "range_to"])]
    pub since: Option<String>,
}

#[derive(Subcommand)]
pub enum DoorsCommands {
    /// Claude Code UserPromptSubmit entry point. Reads hook JSON on stdin and
    /// prints one line per door that fires. ALWAYS exits 0 — a non-zero exit on
    /// this hook event either erases the user's prompt (2) or paints a hook-error
    /// notice into every turn.
    Hook {
        /// Match and print without recording fires
        #[arg(long)]
        dry_run: bool,

        /// Maximum entries to fire per pool (house, book) on one prompt.
        /// Default: $MX_DOORS_BUDGET, else 2
        #[arg(long)]
        budget: Option<usize>,
    },

    /// Claude Code PreToolUse(Agent) entry point. Reads hook JSON on stdin and,
    /// when a door names the dispatched agent, prints one line of JSON that
    /// appends it to the dispatch prompt. ALWAYS exits 0 -- an exit of 2 on this
    /// hook event blocks the dispatch.
    Dispatch {
        /// Match and print without recording fires
        #[arg(long)]
        dry_run: bool,

        /// Maximum entries to fire per pool (house, book) on one dispatch.
        /// Default: $MX_DOORS_BUDGET, else 2
        #[arg(long)]
        budget: Option<usize>,
    },

    /// Run the same engine against plain text, for humans and tests
    Check {
        /// Message to match against
        message: String,

        /// Session id for dedup (default: an ad-hoc "cli" session)
        #[arg(long, default_value = "cli")]
        session: String,

        /// Match and print without recording fires
        #[arg(long)]
        dry_run: bool,

        /// Output as JSON: {"fired":[...],"deferred":N}
        #[arg(long)]
        json: bool,

        /// Maximum entries to fire per pool (house, book).
        /// Default: $MX_DOORS_BUDGET, else 2
        #[arg(long)]
        budget: Option<usize>,

        /// Evaluate under this mode (house, ours, book:<slug>[@n]) instead of
        /// the session's. Writes nothing to doors_session
        #[arg(long, value_name = "MODE")]
        mode: Option<String>,

        /// Append FILE as a terminal paste, in Claude Code's paste envelope
        /// (repeatable)
        #[arg(long = "paste", value_name = "FILE")]
        pastes: Vec<std::path::PathBuf>,

        /// Send the message as a channel block from this user_id
        #[arg(long, value_name = "USER_ID")]
        from: Option<String>,

        /// Show each segment's verdict and every matched door, fired, deferred
        /// or held. Implies --dry-run
        #[arg(long)]
        explain: bool,

        /// Read as this agent on the main thread, as `claude --agent AGENT`
        /// does (default: $MX_CURRENT_AGENT, else none). A subagent's view is
        /// only reachable through `mx doors hook` and `mx doors dispatch`
        #[arg(long, value_name = "AGENT")]
        agent: Option<String>,
    },

    /// Fire telemetry: fires per entry, trigger and origin, plus doors never
    /// fired
    Stats {
        /// Only count fires within this relative window (e.g. 30d, 1w)
        #[arg(long)]
        since: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Delete fire rows so doors become eligible again
    Reset {
        /// Only reset this session (default: every session)
        #[arg(long)]
        session: Option<String>,
    },

    /// Show the session's mode, or set it: house, ours, book:<slug>[@n].
    /// Setting the current mode again starts a fresh epoch
    Mode {
        /// New mode (omit to print the current one)
        mode: Option<String>,

        /// Session id (default: $CLAUDE_CODE_SESSION_ID)
        #[arg(long)]
        session: Option<String>,
    },
}

/// `--expires` in its stored form (absolute RFC 3339 UTC, or "" to clear).
fn parse_expires_arg(s: &str) -> Result<String, String> {
    crate::doors::parse_expires(s, chrono::Utc::now())
}

#[derive(Subcommand)]
pub enum KvCommands {
    /// Get the current value of a key, or specific entries by ID
    Get {
        /// Key name
        key: String,

        /// Entry ID (35), range (35-64), or comma-separated IDs (1,5,12). Formats cannot be combined.
        #[arg(long)]
        id: Option<String>,

        /// Resolve and display linked memory entry (kn- reference)
        #[arg(long)]
        memory: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Set a value (string/counter), set field(s) on a state type, or batch set via --json
    Set {
        /// Key name
        key: String,

        /// Positional arguments: value (string/counter), field value (state),
        /// or key=value pairs (batch state set)
        args: Vec<String>,

        /// JSON value: object for state batch, array for tensor positional set.
        /// Use "-" to read from stdin.
        #[arg(long)]
        json: Option<String>,

        /// Link a memory entry (kn- ID) to this key, or "" to clear
        #[arg(long)]
        memory: Option<String>,

        /// Target a specific entry by ID (numeric or kv-HASH) for --memory
        #[arg(long, requires = "memory")]
        id: Option<String>,
    },

    /// Increment a counter. Errors (exit 5) if the value would not rise
    Inc {
        /// Key name
        key: String,

        /// Amount to increment by; must be positive (default: 1)
        #[arg(long, default_value = "1", allow_negative_numbers = true)]
        by: i64,

        /// Refuse the increment (exit 5) unless the counter is currently N
        #[arg(long, value_name = "N", allow_negative_numbers = true)]
        expect: Option<i64>,
    },

    /// Decrement a counter. Errors (exit 5) if the value would not fall
    Dec {
        /// Key name
        key: String,

        /// Amount to decrement by; must be positive (default: 1)
        #[arg(long, default_value = "1", allow_negative_numbers = true)]
        by: i64,
    },

    /// Push a value onto a history or list
    Push {
        /// Key name
        key: String,

        /// Value to push
        value: String,

        /// Attach structured JSON data to this entry
        #[arg(long)]
        data: Option<String>,

        /// Link a memory entry (kn- ID) to this entry
        #[arg(long)]
        memory: Option<String>,

        /// Trigger phrase that opens this entry as a door (repeatable)
        #[arg(long = "trigger", value_name = "PHRASE")]
        triggers: Vec<String>,

        /// One-line fragment printed when a door fires (defaults to the
        /// entry's first line)
        #[arg(long)]
        fragment: Option<String>,

        /// Where the door may fire (repeatable): house, pinned,
        /// book:<slug>[@n], person:<name>; agent:<name> limits who reads it.
        /// Absent means house, main thread only
        #[arg(long = "scope", value_name = "SCOPE")]
        scope: Vec<String>,

        /// Phrase that holds the door in any segment where it matches
        /// (repeatable; phrase/wildcard grammar, no ` + `)
        #[arg(long = "exclude", value_name = "PHRASE")]
        exclude: Vec<String>,

        /// Skip the pre-burn, so the door can fire later in this same session
        /// (for notes-to-self). By default a door is marked as already seen by
        /// the session that authors it ($CLAUDE_CODE_SESSION_ID). Needs
        /// --trigger
        #[arg(long, requires = "triggers")]
        fire_here: bool,

        /// When the door stops opening: <n>h, <n>d, <n>w from now, or an
        /// RFC 3339 time. Stored as absolute UTC. Needs --trigger
        #[arg(
            long,
            value_name = "WHEN",
            value_parser = parse_expires_arg,
            requires = "triggers",
            allow_hyphen_values = true
        )]
        expires: Option<String>,

        /// Auto-create key in schema if missing (type: history or list)
        #[arg(long, value_name = "TYPE")]
        create: Option<CreateType>,

        /// Maximum entries for the new key (only with --create)
        #[arg(long, requires = "create")]
        max_entries: Option<usize>,
    },

    /// Pop the last value from a list
    Pop {
        /// Key name
        key: String,
    },

    /// Get the last N entries from a history or list
    Last {
        /// Key name
        key: String,

        /// Number of entries (default: 1)
        #[arg(long, default_value = "1")]
        count: usize,

        /// Resolve and display linked memory entry (kn- reference)
        #[arg(long)]
        memory: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Filter by structured data fields (key=value, top-level fields only, repeatable)
        #[arg(long = "where")]
        where_clauses: Vec<String>,

        #[command(flatten)]
        time_range: TimeRangeArgs,
    },

    /// Get history entries since a time reference (ISO-8601 or relative: 1h, 7d, 2w, 30m)
    Since {
        /// Key name
        key: String,

        /// Time reference (e.g., "1h", "7d", "2w", "30m", or ISO-8601)
        timeref: String,

        /// Resolve and display linked memory entry (kn- reference)
        #[arg(long)]
        memory: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Dump all state
    Dump {
        /// Output format: compact or json
        #[arg(long, default_value = "json", value_enum)]
        format: DumpFormat,

        /// Resolve and display linked memory entries (kn- references)
        #[arg(long)]
        memory: bool,
    },

    /// Reset a key to its schema default
    Reset {
        /// Key name
        key: String,
    },

    /// Remove an entry by value or ID from a list/history
    Remove {
        /// Key name
        key: String,

        /// Value substring to match (omit if using --id)
        value: Option<String>,

        /// Remove by entry ID (numeric) or hash (kv-XXXX)
        #[arg(long)]
        id: Option<String>,

        /// Remove all matches (default: first match only)
        #[arg(long)]
        all: bool,
    },

    /// Update an existing entry's value and/or structured data in-place.
    /// Preserves the entry's ID, position, and timestamp.
    Update {
        /// Key name
        key: String,

        /// New value text (omit to change only --data, --trigger, --fragment, --scope, --exclude, --expires or --memory)
        value: Option<String>,

        /// Target entry by ID (numeric index or kv-HASH prefix). Required.
        #[arg(long)]
        id: String,

        /// JSON object to merge into the entry's structured data.
        /// Null field values delete that field from the merged result.
        #[arg(long)]
        data: Option<String>,

        /// Replace the entry's whole trigger list (repeatable). A single
        /// `--trigger ""` clears it.
        #[arg(long = "trigger", value_name = "PHRASE")]
        triggers: Vec<String>,

        /// Set the door fragment; `--fragment ""` clears it and the first-line
        /// rule resumes.
        #[arg(long)]
        fragment: Option<String>,

        /// Replace the entry's whole scope list (repeatable): house, pinned,
        /// book:<slug>[@n], person:<name>, agent:<name>. A single `--scope ""`
        /// clears it back to house.
        #[arg(long = "scope", value_name = "SCOPE")]
        scope: Vec<String>,

        /// Replace the entry's whole exclusion list (repeatable). A single
        /// `--exclude ""` clears it.
        #[arg(long = "exclude", value_name = "PHRASE")]
        exclude: Vec<String>,

        /// Skip the pre-burn, so the door can fire later in this same session
        /// (for notes-to-self). By default a door is marked as already seen by
        /// the session that authors it ($CLAUDE_CODE_SESSION_ID). Needs
        /// --trigger
        #[arg(long, requires = "triggers")]
        fire_here: bool,

        /// When the door stops opening: <n>h, <n>d, <n>w from now, or an
        /// RFC 3339 time. Stored as absolute UTC. "" clears it
        #[arg(
            long,
            value_name = "WHEN",
            value_parser = parse_expires_arg,
            allow_hyphen_values = true
        )]
        expires: Option<String>,

        /// Set the entry's memory pointer (kn- ID); --memory "" clears it
        #[arg(long)]
        memory: Option<String>,
    },

    /// List every entry carrying triggers, with fire counts
    Triggers {
        /// Restrict to one key (default: all keys)
        key: Option<String>,

        /// Only entries whose scope holds this value (no scope counts as house)
        #[arg(long, value_name = "SCOPE")]
        scope: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Search entries in a list/history by substring and/or structured data filters
    Search {
        /// Key name
        key: String,

        /// Search query (case-insensitive substring match on entry values)
        query: Option<String>,

        /// Resolve and display linked memory entry (kn- reference)
        #[arg(long)]
        memory: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Filter by structured data fields (key=value, top-level fields only, repeatable)
        #[arg(long = "where")]
        where_clauses: Vec<String>,

        #[command(flatten)]
        time_range: TimeRangeArgs,
    },

    /// Get N random entries from a history or list
    Random {
        /// Key name
        key: String,

        /// Number of random entries (default: 1)
        #[arg(long, default_value = "1", value_parser = parse_nonzero_usize)]
        count: usize,

        /// Resolve and display linked memory entry
        #[arg(long)]
        memory: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Filter by structured data fields (key=value, top-level fields only, repeatable)
        #[arg(long = "where")]
        where_clauses: Vec<String>,

        #[command(flatten)]
        time_range: TimeRangeArgs,
    },

    /// Count entries in a list/history, optionally filtered
    Count {
        /// Key name
        key: String,

        /// Count only entries matching this substring
        value: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Filter by structured data fields (key=value, top-level fields only, repeatable)
        #[arg(long = "where")]
        where_clauses: Vec<String>,

        #[command(flatten)]
        time_range: TimeRangeArgs,
    },

    /// Migrate existing entries to match current schema data definitions
    Migrate {
        /// Key name
        key: String,

        /// Remove fields not declared in the current schema
        #[arg(long)]
        prune: bool,

        /// Show what would change without modifying data
        #[arg(long)]
        dry_run: bool,
    },

    /// Rename a key, preserving all entries and data
    /// (deprecated: use 'mx kv schema update <key> --name <new>')
    Rename {
        /// Current key name
        old_key: String,
        /// New key name
        new_key: String,
    },

    /// List all defined keys with their types and descriptions
    /// (deprecated: use 'mx kv schema list')
    Keys,

    /// Manage the schema: list, add, drop, and update key definitions
    Schema {
        #[command(subcommand)]
        command: KvSchemaCommands,
    },
}

#[derive(Subcommand)]
pub enum KvSchemaCommands {
    /// List all defined keys with their types and descriptions
    List,

    /// Define a new key of any type
    Add {
        /// Key name
        key: String,

        /// Value type
        #[arg(long, value_enum)]
        r#type: SchemaType,

        /// Maximum entries (history/list); oldest dropped when exceeded
        #[arg(long)]
        max_entries: Option<usize>,

        /// Initial value (counter/string)
        #[arg(long)]
        default: Option<String>,

        /// Minimum value, clamped (counter)
        #[arg(long, allow_hyphen_values = true)]
        min: Option<i64>,

        /// Maximum value, clamped (counter)
        #[arg(long, allow_hyphen_values = true)]
        max: Option<i64>,

        /// Human-readable description of the key's purpose
        #[arg(long)]
        description: Option<String>,

        /// Valid field names for a state key (repeatable or comma-separated)
        #[arg(long, value_delimiter = ',')]
        fields: Vec<String>,

        /// Typed data field definition: name:type[:required] (repeatable).
        /// type is one of string|number|boolean|array|object.
        #[arg(long = "data")]
        data: Vec<String>,
    },

    /// Remove a key's schema definition and its stored data entries
    Drop {
        /// Key name
        key: String,

        /// Required to drop a key that has stored entries
        #[arg(long)]
        force: bool,
    },

    /// Apply safe metadata changes to an existing key (no type changes)
    Update {
        /// Key name
        key: String,

        /// Rename the key (shares the same path as 'mx kv rename')
        #[arg(long)]
        name: Option<String>,

        /// New description (pass "" to clear)
        #[arg(long)]
        description: Option<String>,

        /// New max entries (history/list)
        #[arg(long)]
        max_entries: Option<usize>,

        /// New minimum value (counter)
        #[arg(long, allow_hyphen_values = true)]
        min: Option<i64>,

        /// New maximum value (counter)
        #[arg(long, allow_hyphen_values = true)]
        max: Option<i64>,

        /// Add a new optional data field: name:type (e.g. note:string)
        #[arg(long = "add-field")]
        add_field: Option<String>,

        /// Forbidden: type changes are not allowed; use 'mx kv migrate'
        #[arg(long = "type")]
        type_change: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum WikiCommands {
    /// Sync markdown files to GitHub wiki
    Sync {
        /// Repository (owner/repo format)
        repo: String,

        /// Source file or directory
        source: String,

        /// Custom page name (single file only)
        #[arg(long)]
        page_name: Option<String>,

        /// Dry run - show what would be synced
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
pub enum WorktreeCommands {
    /// Clean up stale git worktrees left behind by Claude Code agent dispatches
    Sweep {
        /// Sweep all repos under ~/recipes/ (default: current repo only)
        #[arg(long)]
        all: bool,

        /// Report what would be cleaned, touch nothing
        #[arg(long)]
        dry_run: bool,

        /// Also clean ambiguous worktrees (dirty, unmerged branch on remote)
        #[arg(long)]
        force: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        // Catches clap config errors (e.g. conflicts_with referencing a
        // nonexistent arg) at test time rather than at runtime.
        Cli::command().debug_assert();
    }

    // `Cli` intentionally does not derive `Debug`, so these helpers match on
    // the parse result rather than using `Result::expect`/`expect_err`.
    fn merge_flags(args: &[&str]) -> (bool, bool) {
        match Cli::try_parse_from(args) {
            Ok(Cli {
                command:
                    Commands::Pr {
                        command: PrCommands::Merge { admin, auto, .. },
                    },
                ..
            }) => (admin, auto),
            Ok(_) => panic!("expected pr merge subcommand"),
            Err(e) => panic!("parse should succeed for {args:?}: {e}"),
        }
    }

    fn parse_err(args: &[&str]) -> clap::Error {
        match Cli::try_parse_from(args) {
            Ok(_) => panic!("expected parse error for {args:?}"),
            Err(e) => e,
        }
    }

    #[test]
    fn pr_merge_accepts_admin() {
        let (admin, auto) = merge_flags(&["mx", "pr", "merge", "375", "--admin"]);
        assert!(admin);
        assert!(!auto);
    }

    #[test]
    fn pr_merge_accepts_auto() {
        let (admin, auto) = merge_flags(&["mx", "pr", "merge", "375", "--auto"]);
        assert!(!admin);
        assert!(auto);
    }

    #[test]
    fn pr_merge_defaults_admin_and_auto_off() {
        let (admin, auto) = merge_flags(&["mx", "pr", "merge", "375"]);
        assert!(!admin);
        assert!(!auto);
    }

    #[test]
    fn pr_merge_admin_and_auto_conflict() {
        let err = parse_err(&["mx", "pr", "merge", "375", "--admin", "--auto"]);
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn pr_merge_admin_works_with_rebase_and_merge_commit() {
        for mode in ["--rebase", "--merge-commit"] {
            let (admin, _) = merge_flags(&["mx", "pr", "merge", "375", mode, "--admin"]);
            assert!(admin, "--admin with {mode} should parse and set admin");
        }
    }

    #[test]
    fn pr_merge_auto_works_with_rebase_and_merge_commit() {
        for mode in ["--rebase", "--merge-commit"] {
            let (_, auto) = merge_flags(&["mx", "pr", "merge", "375", mode, "--auto"]);
            assert!(auto, "--auto with {mode} should parse and set auto");
        }
    }

    fn search_exclude_tags(args: &[&str]) -> Option<String> {
        match Cli::try_parse_from(args) {
            Ok(Cli {
                command:
                    Commands::Memory {
                        command: MemoryCommands::Search { filter, .. },
                    },
                ..
            }) => filter.exclude_tags,
            Ok(_) => panic!("expected memory search subcommand"),
            Err(e) => panic!("parse should succeed for {args:?}: {e}"),
        }
    }

    // `--exclude-tags` is `Option<String>` (comma-separated), not
    // `Option<Vec<String>>` like the neighboring `--tags` -- deliberate,
    // for exact parse parity with wake-fetch (see field doc comment above).
    // Pinning the repeated-flag behavior: an `Option<String>` field with no
    // explicit `action(...)` gets clap's default `Set` action, and *unlike*
    // the (incorrect, pre-test) assumption that Set silently keeps the last
    // occurrence, clap 4's `Set` action actually rejects a second occurrence
    // outright with `ErrorKind::ArgumentConflict` ("cannot be used multiple
    // times"). So repeating `--exclude-tags` fails loud, not silent -- the
    // opposite failure mode from the one that needed guarding against. This
    // test exists so that never regresses to a silent override without a
    // test failing (e.g. if someone later adds `.action(ArgAction::Set)`
    // explicitly, or an `overrides_with`, to "fix" what isn't broken).
    #[test]
    fn search_exclude_tags_repeated_flag_errors_instead_of_silently_overriding() {
        let err = parse_err(&[
            "mx",
            "memory",
            "search",
            "query",
            "--exclude-tags",
            "tier/",
            "--exclude-tags",
            "project/",
        ]);
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn wake_fetch_exclude_tags_repeated_flag_errors_instead_of_silently_overriding() {
        let err = parse_err(&[
            "mx",
            "memory",
            "wake-fetch",
            "--exclude-tags",
            "tier/",
            "--exclude-tags",
            "project/",
        ]);
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn search_exclude_tags_single_flag_carries_comma_separated_prefixes() {
        let value = search_exclude_tags(&[
            "mx",
            "memory",
            "search",
            "query",
            "--exclude-tags",
            "tier/,project/",
        ]);
        assert_eq!(value.as_deref(), Some("tier/,project/"));
    }
}
