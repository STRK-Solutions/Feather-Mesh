package broker

import (
	"bytes"
	_ "embed"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"reflect"
	"regexp"
	"strings"
	"unicode"

	"github.com/STRK-Solutions/Feather-Mesh/web_demo/internal/budget"
)

const MaxBody = 1 << 20
const MaxContext = 32000

//go:embed tools.json
var toolBytes []byte

type Tool struct {
	Name        string `json:"name"`
	Description string `json:"description"`
	Parameters  any    `json:"parameters"`
}
type WireTool struct {
	Type     string `json:"type"`
	Function Tool   `json:"function"`
}
type Call struct {
	ID       string `json:"id"`
	Type     string `json:"type"`
	Function struct {
		Name      string `json:"name"`
		Arguments string `json:"arguments"`
	} `json:"function"`
}
type Message struct {
	Role       string  `json:"role"`
	Content    *string `json:"content"`
	ToolCallID string  `json:"tool_call_id,omitempty"`
	ToolCalls  []Call  `json:"tool_calls,omitempty"`
}
type Request struct {
	Model       string      `json:"model"`
	MaxTokens   int64       `json:"max_tokens"`
	Temperature json.Number `json:"temperature"`
	Reasoning   struct {
		Enabled bool `json:"enabled"`
	} `json:"reasoning"`
	Messages      []Message  `json:"messages"`
	Tools         []WireTool `json:"tools"`
	ToolChoice    string     `json:"tool_choice"`
	Stream        bool       `json:"stream"`
	StreamOptions struct {
		IncludeUsage bool `json:"include_usage"`
	} `json:"stream_options"`
	Provider json.RawMessage `json:"provider"`
}

func StrictDecode(b []byte, v any) error {
	d := json.NewDecoder(bytes.NewReader(b))
	d.DisallowUnknownFields()
	d.UseNumber()
	if err := d.Decode(v); err != nil {
		return err
	}
	if d.Decode(new(any)) != io.EOF {
		return errors.New("invalid trailing JSON")
	}
	return nil
}
func ApprovedTools() []WireTool {
	var tools []Tool
	if StrictDecode(toolBytes, &tools) != nil {
		panic("invalid embedded schema")
	}
	out := make([]WireTool, len(tools))
	for i, t := range tools {
		t.Name = strings.ReplaceAll(t.Name, ".", "__")
		out[i] = WireTool{"function", t}
	}
	return out
}

var tokens = regexp.MustCompile(`\S+`)

func safeSlashToken(s string) bool {
	s = strings.Trim(s, "\"',.)]}`: ")
	if strings.HasPrefix(s, "product://") || strings.HasPrefix(s, "feam.") {
		return true
	}
	for _, safe := range []string{"mm/day", "mm/d", "m/s", "m/s2", "kg/m2", "kg/m^2", "W/m2", "degrees_C/day", "application/vnd.apache.parquet", "image/tiff", "/description", "/assets", "/table", "/raster", "/column_units", "/column_meanings", "/limitations", "/usage_policy", "/version"} {
		if s == safe {
			return true
		}
	}
	return false
}
func Redact(s, secret string) string {
	if secret != "" {
		s = strings.ReplaceAll(s, secret, "[credential]")
	}
	return tokens.ReplaceAllStringFunc(s, func(p string) string {
		v := strings.TrimLeft(p, `"'([{`)
		if (strings.Contains(v, "/") && !safeSlashToken(v)) || strings.HasPrefix(v, "~") || strings.Contains(v, ":\\") || strings.Contains(v, "@") || strings.HasPrefix(v, "sk-") || strings.Contains(v, "Bearer") || strings.Contains(v, "API_KEY=") {
			return "[redacted]"
		}
		return strings.Map(func(r rune) rune {
			if unicode.IsControl(r) {
				return -1
			}
			return r
		}, p)
	})
}
func systemContent(s, secret string) string {
	lines := strings.Split(s, "\n")
	const marker = "Structured local task state: "
	for i, line := range lines {
		if strings.HasPrefix(line, marker) {
			var state any
			if json.Unmarshal([]byte(strings.TrimPrefix(line, marker)), &state) == nil {
				encoded, _ := json.Marshal(scrub(state, secret, true))
				lines[i] = marker + string(encoded)
				continue
			}
		}
		lines[i] = Redact(line, secret)
	}
	return strings.Join(lines, "\n")
}

var metadataFields = func() map[string]bool {
	m := map[string]bool{}
	for _, s := range strings.Fields("operations drafts summary overwrite question choices protocol tool status result error kind operation_id handle reference version manifest_revision expected_manifest_revision data_kind data_format quality classification entries coverage namespace available revision observed_at freshness integrity_verified asset_count estimated_asset_bytes assets id role media_type size next_cursor snapshot_fingerprint result_limit truncated topic excerpt state completed_at input_tokens output_tokens cost_usd missing_fields title description tags task current_draft candidates selected position completed_results complete match_basis source provenance scientific_meanings_units_time_policy_lineage_limitations physical_schema_grid_dimensions current_bytes candidate_count scope products mismatches availability request action selection inspection operation column columns filter op value aggregate aggregate_column limit asset band x y width height recover schema_version product_id local_inspection error_kind delivered observed_sha256 verification copied_at name intended_use limitations usage_policy lineage owner_team table raster quality_evidence column_meanings column_units partition_columns key_columns nullable row_count schema_fingerprint datetime start_datetime end_datetime bbox semantics crs nodata transform footprint band_types color_type geo_key_directory physical_type") {
		m[s] = true
	}
	return m
}()

func privateField(k string) bool {
	for _, field := range strings.Fields("path project_root project_access_path output_path destination receipt_path code contact producer reason message canonical_root") {
		if k == field {
			return true
		}
	}
	return false
}
func scrub(v any, secret string, metadata bool) any {
	switch x := v.(type) {
	case string:
		return Redact(x, secret)
	case []any:
		if len(x) > 100 {
			x = x[:100]
		}
		for i := range x {
			x[i] = scrub(x[i], secret, metadata)
		}
		return x
	case map[string]any:
		if metadata && (x["source"] == "local_inspection" || x["source"] == "calculation") {
			y := map[string]any{"availability": "restricted"}
			for _, k := range []string{"reference", "version", "manifest_revision", "source", "observed_at"} {
				if v, ok := x[k]; ok {
					y[k] = scrub(v, secret, true)
				}
			}
			return y
		}
		y := map[string]any{}
		for k, v := range x {
			if privateField(k) {
				continue
			}
			if !metadata || metadataFields[k] {
				dynamic := k == "column_meanings" || k == "column_units" || k == "columns" || k == "nullable" || k == "semantics" || k == "quality_evidence"
				y[Redact(k, secret)] = scrub(v, secret, metadata && !dynamic)
			}
		}
		return y
	default:
		return v
	}
}

// Prepare accepts the existing RouterProvider wire protocol and replaces all
// routing policy with signed operator policy. Client schema/profile changes
// cannot introduce a tool, model, provider, URL, reasoning, or retry option.
func Prepare(b []byte, a budget.Allocation, secret string) ([]byte, map[string]bool, error) {
	var r Request
	if len(b) > MaxBody || StrictDecode(b, &r) != nil || r.Model != budget.Model || !r.Stream || !r.StreamOptions.IncludeUsage || r.Reasoning.Enabled || r.MaxTokens < 1 || r.MaxTokens > a.MaxOutputTokens || r.Temperature.String() != "0" || len(r.Messages) == 0 || len(r.Messages) > 100 || len(r.Tools) > len(ApprovedTools()) {
		return nil, nil, budget.ErrInvalid
	}
	// Guided lessons share the conversation but cannot request new tools.
	// Requiring an explicit choice avoids implicitly restoring tool authority.
	guided := len(r.Tools) == 0
	if guided && r.ToolChoice != "none" || !guided && r.ToolChoice != "auto" {
		return nil, nil, budget.ErrInvalid
	}
	approved := map[string]WireTool{}
	for _, t := range ApprovedTools() {
		approved[t.Function.Name] = t
	}
	names := map[string]bool{}
	for i, t := range r.Tools {
		expected, ok := approved[t.Function.Name]
		if !ok || names[t.Function.Name] || !reflect.DeepEqual(t, expected) {
			return nil, nil, budget.ErrInvalid
		}
		names[t.Function.Name] = true
		r.Tools[i] = expected
	}
	historyNames := names
	if guided {
		r.Tools = []WireTool{}
		historyNames = map[string]bool{}
		for name := range approved {
			historyNames[name] = true
		}
	}
	total := 0
	for i := range r.Messages {
		m := &r.Messages[i]
		if m.Role != "system" && m.Role != "assistant" && m.Role != "tool" && m.Role != "user" {
			return nil, nil, budget.ErrInvalid
		}
		if m.Content != nil {
			total += len(*m.Content)
			text := Redact(*m.Content, secret)
			if m.Role == "system" {
				text = systemContent(*m.Content, secret)
			}
			if m.Role == "tool" {
				var v any
				if json.Unmarshal([]byte(*m.Content), &v) != nil {
					return nil, nil, budget.ErrInvalid
				}
				filtered, _ := json.Marshal(scrub(v, secret, true))
				text = string(filtered)
			}
			m.Content = &text
		}
		if len(m.ToolCalls) > 8 {
			return nil, nil, budget.ErrInvalid
		}
		for j := range m.ToolCalls {
			c := &m.ToolCalls[j]
			if c.ID == "" || len(c.ID) > 128 || c.Type != "function" || !historyNames[c.Function.Name] {
				return nil, nil, budget.ErrInvalid
			}
			var args any
			if json.Unmarshal([]byte(c.Function.Arguments), &args) != nil {
				return nil, nil, budget.ErrInvalid
			}
			v, _ := json.Marshal(scrub(args, secret, false))
			c.Function.Arguments = string(v)
		}
	}
	if total > MaxContext {
		return nil, nil, budget.ErrInvalid
	}
	// Provider fields supplied by the sandbox are never forwarded.
	provider := map[string]any{"only": []string{budget.Provider}, "allow_fallbacks": false, "require_parameters": true, "data_collection": "deny", "max_price": map[string]json.Number{"prompt": usd(a.InputPrice), "completion": usd(a.OutputPrice)}}
	r.Provider, _ = json.Marshal(provider)
	r.MaxTokens = a.MaxOutputTokens
	out, err := json.Marshal(r)
	if err != nil || len(out) > MaxBody {
		return nil, nil, budget.ErrInvalid
	}
	return out, names, nil
}
func usd(micros int64) json.Number {
	return json.Number(fmt.Sprintf("%d.%06d", micros/1_000_000, micros%1_000_000))
}
