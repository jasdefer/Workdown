// Typed HTTP client wrapping the API envelope.
//
// The envelope is `{ data?: T, diagnostics: Diagnostic[], error?: string }`
// and is the same shape for every endpoint. Centralising the unwrap here
// keeps every call site free of optional-chaining boilerplate on
// `diagnostics`.
//
// `error` is present only on a hard operational failure (the request was
// understood but couldn't be carried out — unknown item, invalid op, I/O
// error). Save-with-warning successes return `data` + `diagnostics` with
// no `error`. See the server's `envelope.rs` for the full contract.

import type { CreateItem } from './generated/CreateItem';
import type { CreateItemResult } from './generated/CreateItemResult';
import type { CreateField } from './generated/CreateField';
import type { CreateView } from './generated/CreateView';
import type { Diagnostic } from './generated/Diagnostic';
import type { FieldDefinitionWrite } from './generated/FieldDefinitionWrite';
import type { FieldMutation } from './generated/FieldMutation';
import type { FieldPreview } from './generated/FieldPreview';
import type { FieldUsage } from './generated/FieldUsage';
import type { GitCommitPreview } from './generated/GitCommitPreview';
import type { GitCommitRequest } from './generated/GitCommitRequest';
import type { GitCommitResult } from './generated/GitCommitResult';
import type { GitPullResult } from './generated/GitPullResult';
import type { GitPushResult } from './generated/GitPushResult';
import type { GitStatus } from './generated/GitStatus';
import type { FieldMutationResult } from './generated/FieldMutationResult';
import type { ItemDeletion } from './generated/ItemDeletion';
import type { ItemDetail } from './generated/ItemDetail';
import type { PreviewField } from './generated/PreviewField';
import type { PreviewRule } from './generated/PreviewRule';
import type { ProjectIdentity } from './generated/ProjectIdentity';
import type { ReorderFields } from './generated/ReorderFields';
import type { RuleDefinitionWrite } from './generated/RuleDefinitionWrite';
import type { RulePreview } from './generated/RulePreview';
import type { SchemaData } from './generated/SchemaData';
import type { SchemaDefinitionData } from './generated/SchemaDefinitionData';
import type { SchemaMutationResult } from './generated/SchemaMutationResult';
import type { StartTimer } from './generated/StartTimer';
import type { TimerMode } from './generated/TimerMode';
import type { TimerStartOutcome } from './generated/TimerStartOutcome';
import type { TimerState } from './generated/TimerState';
import type { TimerStopResult } from './generated/TimerStopResult';
import type { UpdateView } from './generated/UpdateView';
import type { ViewPage } from './generated/ViewPage';
import type { ViewDefinition } from './generated/ViewDefinition';
import type { ViewMutationResult } from './generated/ViewMutationResult';
import type { ViewSummary } from './generated/ViewSummary';

export interface ApiResult<T> {
	data?: T;
	diagnostics: Diagnostic[];
	error?: string;
	status: number;
}

export async function request<T>(
	method: string,
	path: string,
	body?: unknown
): Promise<ApiResult<T>> {
	// Build the RequestInit conditionally rather than setting fields
	// to `undefined` — with tsconfig's `exactOptionalPropertyTypes`,
	// `body: undefined` is rejected (the spec types `body` as
	// `BodyInit | null`, no `undefined`).
	const init: RequestInit =
		body !== undefined
			? {
					method,
					headers: { 'content-type': 'application/json' },
					body: JSON.stringify(body)
				}
			: { method };

	// A network-level failure (server restarting, machine offline) makes
	// `fetch` reject; a truncated reply makes `JSON.parse` throw. Both
	// become an ordinary error result — every caller already handles
	// `error`, and a rejection here would escape fire-and-forget call
	// sites and strand their in-flight state (a stuck `busy` flag
	// disabling the timer controls, for one). Status `0` marks "no
	// response at all", as `XMLHttpRequest` does.
	try {
		const response = await fetch(path, init);

		// 204 (and any empty body — e.g. 404) is normalised to
		// `{ diagnostics: [] }` so callers never see a parse error from
		// `.json()` on an empty body.
		const text = await response.text();
		const envelope =
			text.length > 0
				? (JSON.parse(text) as { data?: T; diagnostics?: Diagnostic[]; error?: string })
				: {};

		// Same conditional-spread pattern for `data`/`error` — omitted on
		// absence, not set to `undefined` (exactOptionalPropertyTypes).
		return {
			...(envelope.data !== undefined ? { data: envelope.data } : {}),
			diagnostics: envelope.diagnostics ?? [],
			...(envelope.error !== undefined ? { error: envelope.error } : {}),
			status: response.status
		};
	} catch (failure) {
		return {
			diagnostics: [],
			error: failure instanceof Error ? failure.message : 'The request failed to reach the server.',
			status: 0
		};
	}
}

const PROJECT_URL = '/api/project';

/**
 * The address of the project's own logo. Not fetched through `request`:
 * it is an image, used as the `src` of an `<img>` and the `href` of the
 * tab icon. It answers `404` unless the project identity says
 * `has_logo`.
 */
export const PROJECT_LOGO_URL = `${PROJECT_URL}/logo`;

export const api = {
	getViews: () => request<ViewSummary[]>('GET', '/api/views'),
	/**
	 * Fetch a view's data. `pick` is the reader's pick in the view's
	 * quick filter (`quickFilter.ts` `pickRequestParam`): a value, `''`
	 * for the items without one, omitted for the whole view. Nothing is
	 * persisted.
	 */
	getView: (id: string, pick?: string) => {
		const query = pick === undefined ? '' : `?pick=${encodeURIComponent(pick)}`;
		return request<ViewPage>('GET', `/api/views/${encodeURIComponent(id)}${query}`);
	},
	/**
	 * Create a view. `name` is slugged to the id server-side; `definition`
	 * is the kind + slots (no id); `filter` and `sort` are the optional
	 * structured filter and item order.
	 */
	createView: (body: CreateView) => request<ViewMutationResult>('POST', '/api/views', body),
	/**
	 * The persisted view decomposed for the edit form: the flat definition
	 * (no id, no where, no sort; a metric view's rows carry structured
	 * `filter` clauses) plus the view-level filter as structured clauses
	 * and the order as structured sort keys — exactly the shape
	 * `updateView` takes back.
	 */
	getViewDefinition: (id: string) =>
		request<ViewDefinition>('GET', `/api/views/${encodeURIComponent(id)}/definition`),
	/**
	 * Replace a view's whole definition. A non-null `name` renames the view
	 * (re-slugged server-side); the result's `view_id` is the id after the
	 * write, so navigate by it.
	 */
	updateView: (id: string, body: UpdateView) =>
		request<ViewMutationResult>('PUT', `/api/views/${encodeURIComponent(id)}`, body),
	/** Delete a view from `views.yaml` (and its stale rendered file). */
	deleteView: (id: string) =>
		request<ViewMutationResult>('DELETE', `/api/views/${encodeURIComponent(id)}`),
	getSchema: () => request<SchemaData>('GET', '/api/schema'),
	/**
	 * The schema editor's payload: every field's full definition, the
	 * rules, the type system's tables and a content hash of `schema.yaml`.
	 * Read from the schema file alone, so it answers while the items
	 * directory is broken; a schema that does not parse is a `422` with
	 * the load diagnostic. Only the `/schema` page fetches it.
	 */
	getSchemaDefinition: () => request<SchemaDefinitionData>('GET', '/api/schema/definition'),
	/**
	 * Add a field at the end of `fields:` in `schema.yaml`. `201` with the
	 * name; a taken name is a `409`, a definition that would not load a
	 * `422`, each with the reason in `error`. Save-with-warning as for
	 * items: a write that loads but fails a cross-file check is written and
	 * the findings ride back in `diagnostics`.
	 */
	createField: (body: CreateField) =>
		request<SchemaMutationResult>('POST', '/api/schema/fields', body),
	/**
	 * Replace a field's plain properties, keeping its position and its
	 * recipe. An unknown name is a `404`; a definition that would not load
	 * is a `422`.
	 */
	updateField: (name: string, definition: FieldDefinitionWrite) =>
		request<SchemaMutationResult>(
			'PUT',
			`/api/schema/fields/${encodeURIComponent(name)}`,
			definition
		),
	/**
	 * Remove a field. With `dropValues` every item holding the key is
	 * rewritten without it and named in `rewritten_items`; without, the
	 * items keep the key and their unknown-field warnings ride back in
	 * `diagnostics`. The `id` field and a field a config role names are
	 * refused with a `422`.
	 */
	deleteField: (name: string, options: { dropValues: boolean }) =>
		request<SchemaMutationResult>(
			'DELETE',
			`/api/schema/fields/${encodeURIComponent(name)}${options.dropValues ? '?drop_values=true' : ''}`
		),
	/**
	 * What depends on a field: the parse error removing it would cause,
	 * or the diagnostics it would introduce. The panel asks on open to
	 * fill its usage section and decide whether Remove is allowed.
	 */
	getFieldUsage: (name: string) =>
		request<FieldUsage>('GET', `/api/schema/fields/${encodeURIComponent(name)}/usage`),
	/**
	 * Rewrite the order of `fields:` from the full name list. A list that
	 * is not a permutation of the current names (stale after another tab
	 * added or removed a field) is a `422`. Not `/fields/order`: a field
	 * named `order` would clash with it.
	 */
	reorderFields: (body: ReorderFields) =>
		request<SchemaMutationResult>('PUT', '/api/schema/field-order', body),
	/**
	 * Add a rule at the end of `rules:` in `schema.yaml`. `201` with the
	 * name; a taken name is a `409`, rows the server cannot write as one
	 * rule or a rule the schema would not load with a `422`. Save-with-
	 * warning as for fields: the items the rule now flags ride back in
	 * `diagnostics`.
	 */
	createRule: (body: RuleDefinitionWrite) =>
		request<SchemaMutationResult>('POST', '/api/schema/rules', body),
	/**
	 * Replace a rule, keeping its position; a different name in the body
	 * renames it. An unknown name is a `404`, a new name another rule has
	 * a `409`.
	 */
	updateRule: (name: string, body: RuleDefinitionWrite) =>
		request<SchemaMutationResult>('PUT', `/api/schema/rules/${encodeURIComponent(name)}`, body),
	/** Remove a rule. An unknown name is a `404`. */
	deleteRule: (name: string) =>
		request<SchemaMutationResult>('DELETE', `/api/schema/rules/${encodeURIComponent(name)}`),
	/**
	 * What a field draft would be written as, and whether the schema would
	 * load with it and keep the field, without writing. `200` whatever
	 * the draft's problems, which come back in `problem`; the panel's
	 * YAML pane and pre-save verdict. Not `/fields/preview`: a field
	 * named `preview` would clash with it.
	 */
	previewField: (body: PreviewField) =>
		request<FieldPreview>('POST', '/api/schema/field-preview', body),
	/**
	 * What a rule draft would be written as, and whether the schema would
	 * still load with it, without writing. `200` whatever the draft's
	 * problems, which come back in `problem`; the panel's YAML pane and
	 * pre-save verdict. Not `/rules/preview`: a rule named `preview`
	 * would clash with it.
	 */
	previewRule: (body: PreviewRule) =>
		request<RulePreview>('POST', '/api/schema/rule-preview', body),
	/**
	 * The project's identity — name and description. Answered from the
	 * config the server read at start, so it survives a project that
	 * can't load (every other read then answers 422).
	 */
	getProject: () => request<ProjectIdentity>('GET', PROJECT_URL),
	getItem: (id: string) => request<ItemDetail>('GET', `/api/items/${encodeURIComponent(id)}`),
	setField: (id: string, field: string, mutation: FieldMutation) =>
		request<FieldMutationResult>(
			'POST',
			`/api/items/${encodeURIComponent(id)}/fields/${encodeURIComponent(field)}`,
			mutation
		),
	createItem: (body: CreateItem) => request<CreateItemResult>('POST', '/api/items', body),
	/**
	 * What deleting an item would do, without doing it. `query` carries
	 * the reader's choices (`itemDeletion.ts` `deletionQuery`), the same
	 * string `deleteItem` takes, so the answer describes that deletion.
	 */
	getItemDeletion: (id: string, query: string) =>
		request<ItemDeletion>('GET', `/api/items/${encodeURIComponent(id)}/deletion${query}`),
	/** Delete an item, and with it what `query` asks for. */
	deleteItem: (id: string, query: string) =>
		request<ItemDeletion>('DELETE', `/api/items/${encodeURIComponent(id)}${query}`),
	/**
	 * The git sync status. `fetch` contacts the remote first so `behind`
	 * is current — used on first load and explicit refreshes; the cheap
	 * local-only variant answers the file-change pings.
	 */
	getGitStatus: (fetch: boolean) =>
		request<GitStatus>('GET', `/api/git${fetch ? '?fetch=true' : ''}`),
	gitPull: () => request<GitPullResult>('POST', '/api/git/pull'),
	gitPush: () => request<GitPushResult>('POST', '/api/git/push'),
	/**
	 * What a commit from here would cover and say — the confirmation
	 * dialog's contents. Read-only; asking again is free.
	 */
	getGitCommitPreview: () => request<GitCommitPreview>('GET', '/api/git/commit-preview'),
	/**
	 * Commit the workdown paths with `message`, then pull if behind and
	 * push — one server action. `files` is the list the dialog showed; a
	 * 409 means the set moved and the preview must be reloaded.
	 */
	gitCommit: (body: GitCommitRequest) => request<GitCommitResult>('POST', '/api/git/commit', body),
	getTimer: () => request<TimerState>('GET', '/api/timer'),
	/**
	 * Start the timer on an item. `confirmed` is the second leg of the
	 * roll-up confirmation round trip: a `needs_confirmation` outcome
	 * means show the dialog and send the same request again with `true`.
	 */
	startTimer: (item: string, mode: TimerMode, confirmed = false) =>
		request<TimerStartOutcome>('POST', '/api/timer/start', {
			item,
			mode,
			confirmed
		} satisfies StartTimer),
	stopTimer: () => request<TimerStopResult>('POST', '/api/timer/stop', {}),
	endBreak: () => request<TimerState>('POST', '/api/timer/break/end', {})
};
