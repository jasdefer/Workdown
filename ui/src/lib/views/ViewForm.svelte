<!--
  Compose a view: name → kind → the slots that kind needs (field pickers
  constrained by schema metadata) → the optional display roles → an
  optional filter (reusing FilterBuilder) → an optional sort (SortEditor)
  → Save. Save is gated until the name and required slots are filled; the
  server re-validates and any diagnostics surface.

  Two modes, one form. Without `initial` it creates: on save the view is
  POSTed and we navigate to it. With `initial` (the view's id plus the
  seed from `GET /api/views/{id}/definition`) it edits: the form starts
  from the persisted definition and PUTs the replacement. The name field
  seeds from the prettified id — name → id is lossy — and is sent only
  when actually changed, so an untouched name never causes a rename. Edit mode also
  carries the one destructive action on a view, Delete, behind a
  confirmation.
-->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import type { Clause } from '$lib/api/generated/Clause';
	import type { SortSpec } from '$lib/api/generated/SortSpec';
	import type { ViewType } from '$lib/api/generated/ViewType';
	import { api } from '$lib/api/client';
	import { schemaStore } from '$lib/stores/schema.svelte';
	import { sectionNames } from '$lib/ui/viewNavEntries';
	import ConfirmDialog from '$lib/ui/ConfirmDialog.svelte';
	import FilterBuilder from '$lib/filters/FilterBuilder.svelte';
	import GanttInput from './GanttInput.svelte';
	import MetricRowsEditor from './MetricRowsEditor.svelte';
	import SortEditor from './SortEditor.svelte';
	import {
		COLOR_NONE,
		displayPayload,
		roleOptions,
		seedDisplay,
		textRoleCandidates,
		type DisplaySeed
	} from './displayRoles';
	import { prettifyId } from './prettify';
	import { viewHref } from './viewLink';
	import { QUICK_FILTER_SLOT } from '$lib/api/generated/viewSlots';
	import {
		AGGREGATES,
		BUCKETS,
		VIEW_KINDS,
		VIEW_KIND_CONTROLS,
		WEEKDAYS,
		isDefinitionComplete,
		kindLabel,
		slotOptions
	} from './viewKinds';

	interface Props {
		/** Present in edit mode: the view being edited and its persisted state. */
		initial?: {
			id: string;
			definition: Record<string, unknown>;
			filter: Clause[];
			sort: SortSpec[];
		};
	}

	let { initial }: Props = $props();

	/**
	 * Split a persisted flat definition into the form's working parts:
	 * the kind, the navigation section, the kind's slots, and the display
	 * roles (`displayRoles.ts` owns how the `display:` block is read and
	 * written back). The filter and the sort are not in here: they
	 * arrive structured beside the definition, never inside it.
	 */
	function seedFromDefinition(source: Record<string, unknown> | undefined): {
		kind: ViewType;
		section: string;
		quickFilter: string;
		slots: Record<string, unknown>;
		display: DisplaySeed;
	} {
		if (source === undefined) {
			return {
				kind: 'board',
				section: '',
				quickFilter: '',
				slots: {},
				display: seedDisplay(undefined)
			};
		}
		const { type, display, section, quick_filter: quickFilter, ...slots } = source;
		return {
			kind: type as ViewType,
			section: typeof section === 'string' ? section : '',
			quickFilter: typeof quickFilter === 'string' ? quickFilter : '',
			slots,
			display: seedDisplay(display)
		};
	}

	// Seeded once from the resolved prop — the host re-keys this component
	// when the edited view changes, so these deliberately don't track.
	const seeded = untrack(() => seedFromDefinition(initial?.definition));
	// The name a saved edit compares against: sending it unchanged would
	// be a no-op rename at best and an accidental one at worst.
	const initialName = untrack(() => (initial !== undefined ? prettifyId(initial.id) : ''));
	// The filter and sort seeds, resolved once and used both as the
	// working state's start value and as their editor's seed, so the two
	// cannot diverge.
	const initialFilter = untrack(() => initial?.filter ?? []);
	const initialSort = untrack(() => initial?.sort ?? []);

	let name = $state(initialName);
	let kind = $state<ViewType>(seeded.kind);
	let definition = $state<Record<string, unknown>>(seeded.slots);
	// Kind-independent: a kind switch resets the slots and leaves the
	// display roles alone.
	let displayDraft = $state(seeded.display.draft);
	let filterClauses = $state<Clause[]>(initialFilter);
	// Kind-independent like the filter and the display roles, so a kind
	// switch (which resets the slots) leaves the sort keys alone.
	let sortKeys = $state<SortSpec[]>(initialSort);
	// The navigation section, kept out of the slots for the same reason:
	// where a view is listed has nothing to do with its kind.
	let section = $state(seeded.section);
	// The field the view page offers as a quick filter; kind-independent
	// like the section, so it is kept out of the slots too.
	let quickFilter = $state(seeded.quickFilter);
	// The sections other views already name, offered as suggestions so a
	// view joins an existing section by picking it rather than by
	// retyping its name exactly. A new section is made by typing one.
	const knownSections = $derived(sectionNames(page.data.views ?? []));
	let saving = $state(false);
	let error = $state<string | null>(null);
	let deleting = $state(false);
	let confirmingDelete = $state(false);
	let deleteButton = $state<HTMLButtonElement>();

	onMount(() => {
		void schemaStore.load();
	});

	const controls = $derived(VIEW_KIND_CONTROLS[kind]);
	const complete = $derived(name.trim() !== '' && isDefinitionComplete(kind, definition));

	// What the display roles can name: the text roles and `fields` take
	// any field and the virtual `id`; the tint needs a color field.
	const textCandidates = $derived(
		textRoleCandidates(schemaStore.fields.map((field) => field.name))
	);
	const colorCandidates = $derived(
		schemaStore.fields.filter((field) => field.field_type === 'color').map((field) => field.name)
	);
	const textRoles = [
		{ key: 'title', label: 'Title' },
		{ key: 'subtitle', label: 'Subtitle' }
	] as const;
	// The fields a quick filter can switch by, plus the saved one when the
	// schema no longer has it — it must stay visible to be changed.
	const quickFilterOptions = $derived(
		roleOptions(
			slotOptions(schemaStore.fields, QUICK_FILTER_SLOT).map((option) => option.value),
			quickFilter
		)
	);
	// `none` is the tint's off switch, offered by its own entry.
	const colorOptions = $derived(
		roleOptions(colorCandidates, displayDraft.color === COLOR_NONE ? '' : displayDraft.color)
	);

	function scalar(key: string): string {
		return typeof definition[key] === 'string' ? definition[key] : '';
	}

	function list(key: string): string[] {
		return Array.isArray(definition[key]) ? (definition[key] as string[]) : [];
	}

	function setSlot(key: string, value: string | string[] | undefined): void {
		if (value === undefined || value === '' || (Array.isArray(value) && value.length === 0)) {
			// Drop the key without a dynamic `delete`.
			definition = Object.fromEntries(
				Object.entries(definition).filter(([existing]) => existing !== key)
			);
		} else {
			definition = { ...definition, [key]: value };
		}
	}

	function onKindChange(event: Event & { currentTarget: HTMLSelectElement }): void {
		chooseKind(event.currentTarget.value as ViewType);
	}

	// A kind switch resets the slots; a freshly mounted `MetricRowsEditor`
	// or `GanttInput` re-seeds its own part of the definition. Returning
	// to the seeded kind restores the persisted slots, so browsing other
	// kinds and coming back never loses them. The display roles are kept
	// either way — they are kind-independent.
	function chooseKind(next: ViewType): void {
		kind = next;
		definition = next === seeded.kind ? { ...seeded.slots } : {};
	}

	// ── Working days ────────────────────────────────────────────────────

	function toggleWorkingDay(day: string, checked: boolean): void {
		const set = new Set(list('working_days'));
		if (checked) set.add(day);
		else set.delete(day);
		setSlot('working_days', [...set]);
	}

	// ── Save ────────────────────────────────────────────────────────────

	async function save(): Promise<void> {
		saving = true;
		error = null;
		const payload: Record<string, unknown> = { type: kind, ...definition };
		const display = displayPayload(
			displayDraft,
			seeded.display.keepEmptyFields,
			seeded.display.rest
		);
		if (display !== undefined) {
			payload.display = display;
		}
		// An emptied field means "no section": the slot is left out, since
		// core refuses a blank name.
		const sectionName = section.trim();
		if (sectionName !== '') {
			payload.section = sectionName;
		}
		if (quickFilter !== '') {
			payload.quick_filter = quickFilter;
		}
		// The filter and the sort travel structured beside the definition;
		// core serializes both into their `views.yaml` slots.
		const result =
			initial !== undefined
				? await api.updateView(initial.id, {
						name: name !== initialName ? name : null,
						definition: payload,
						filter: filterClauses,
						sort: sortKeys
					})
				: await api.createView({
						name,
						definition: payload,
						filter: filterClauses,
						sort: sortKeys
					});
		saving = false;
		if (result.error !== undefined) {
			error = result.error;
			return;
		}
		if (result.data) {
			await goto(viewHref(result.data.view_id), {
				invalidateAll: true
			});
		}
	}

	// ── Delete ──────────────────────────────────────────────────────────

	async function deleteView(viewId: string): Promise<void> {
		deleting = true;
		error = null;
		const result = await api.deleteView(viewId);
		deleting = false;
		if (result.error !== undefined) {
			error = result.error;
			return;
		}
		// The view is gone: leave its form and refresh the navigation list.
		await goto('/', { invalidateAll: true });
	}
</script>

<div class="view-form">
	<h1>{initial !== undefined ? 'Edit view' : 'New view'}</h1>

	<label class="row">
		<span class="label">Name</span>
		<input type="text" bind:value={name} placeholder="e.g. Open issues board" />
	</label>

	<label class="row">
		<span class="label">Section (optional)</span>
		<input
			type="text"
			bind:value={section}
			list="view-form-sections"
			placeholder="e.g. Charts — views in one section share a menu in the header"
		/>
		<datalist id="view-form-sections">
			{#each knownSections as known (known)}
				<option value={known}></option>
			{/each}
		</datalist>
	</label>

	<label class="row">
		<span class="label">Kind</span>
		<select value={kind} onchange={onKindChange}>
			{#each VIEW_KINDS as option (option)}
				<option value={option}>{kindLabel(option)}</option>
			{/each}
		</select>
	</label>

	{#each controls as control (control.control + ('key' in control ? control.key : ''))}
		{#if control.control === 'field'}
			<label class="row">
				<span class="label">{control.label}{control.optional ? '' : ' *'}</span>
				<select
					value={scalar(control.key)}
					onchange={(event) => {
						setSlot(control.key, event.currentTarget.value);
					}}
				>
					<option value="">{control.optional ? '— none —' : 'Select field…'}</option>
					{#each slotOptions(schemaStore.fields, control.slot) as option (option.value)}
						<option value={option.value}>{option.label}</option>
					{/each}
				</select>
			</label>
		{:else if control.control === 'aggregate'}
			<label class="row">
				<span class="label">{control.label} *</span>
				<select
					value={scalar(control.key)}
					onchange={(event) => {
						setSlot(control.key, event.currentTarget.value);
					}}
				>
					<option value="">Select…</option>
					{#each AGGREGATES as aggregate (aggregate)}
						<option value={aggregate}>{aggregate}</option>
					{/each}
				</select>
			</label>
		{:else if control.control === 'bucket'}
			<label class="row">
				<span class="label">{control.label}</span>
				<select
					value={scalar(control.key)}
					onchange={(event) => {
						setSlot(control.key, event.currentTarget.value);
					}}
				>
					<option value="">— none —</option>
					{#each BUCKETS as bucket (bucket)}
						<option value={bucket}>{bucket}</option>
					{/each}
				</select>
			</label>
		{:else if control.control === 'ganttInput'}
			<GanttInput {definition} onslot={setSlot} />
		{:else if control.control === 'workingDays'}
			<div class="row">
				<span class="label">{control.label}</span>
				<div class="checks">
					{#each WEEKDAYS as day (day)}
						<label class="check">
							<input
								type="checkbox"
								checked={list('working_days').includes(day)}
								onchange={(event) => {
									toggleWorkingDay(day, event.currentTarget.checked);
								}}
							/>
							{day.slice(0, 3)}
						</label>
					{/each}
				</div>
			</div>
		{:else if control.control === 'metrics'}
			<div class="row">
				<span class="label">Metrics *</span>
				<MetricRowsEditor
					initial={Array.isArray(definition.metrics)
						? (definition.metrics as Record<string, unknown>[])
						: undefined}
					onchange={(metrics) => {
						definition = { ...definition, metrics };
					}}
				/>
			</div>
		{/if}
	{/each}

	<div class="cross-cutting-section">
		<span class="label">Display (optional)</span>
		<p class="hint">
			What an item shows in this view. A role left on default follows the project's
			<code>defaults.display</code>.
		</p>
		<div class="roles">
			{#each textRoles as role (role.key)}
				<label class="row">
					<span class="label">{role.label}</span>
					<select bind:value={displayDraft[role.key]}>
						<option value="">— default —</option>
						{#each roleOptions(textCandidates, displayDraft[role.key]) as option (option)}
							<option value={option}>{option}</option>
						{/each}
					</select>
				</label>
			{/each}
			{#if colorOptions.length > 0 || displayDraft.color !== ''}
				<label class="row">
					<span class="label">Color</span>
					<select bind:value={displayDraft.color}>
						<option value="">— default —</option>
						<option value={COLOR_NONE}>None (no tint)</option>
						{#each colorOptions as option (option)}
							<option value={option}>{option}</option>
						{/each}
					</select>
				</label>
			{/if}
		</div>
		<div class="row">
			<span class="label">Fields</span>
			<select
				multiple
				size={Math.min(textCandidates.length, 8)}
				onchange={(event) => {
					displayDraft.fields = [...event.currentTarget.selectedOptions].map(
						(option) => option.value
					);
				}}
			>
				{#each textCandidates as option (option)}
					<option value={option} selected={displayDraft.fields.includes(option)}>{option}</option>
				{/each}
			</select>
			<span class="hint">None selected = the default fields.</span>
		</div>
	</div>

	<div class="cross-cutting-section">
		<label class="row">
			<span class="label">Quick filter (optional)</span>
			<select bind:value={quickFilter}>
				<option value="">— none —</option>
				{#each quickFilterOptions as option (option)}
					<option value={option}>{option}</option>
				{/each}
			</select>
		</label>
		<p class="hint">
			The view page lists this field's values, and one click narrows the view to a value: one board
			for every person instead of one view each.
		</p>
	</div>

	<div class="cross-cutting-section">
		<span class="label">Filter (optional)</span>
		<FilterBuilder
			initialClauses={initialFilter}
			onchange={(clauses: Clause[]) => {
				filterClauses = clauses;
			}}
		/>
	</div>

	<div class="cross-cutting-section">
		<span class="label">Sort (optional)</span>
		<SortEditor
			initial={initialSort}
			onchange={(keys: SortSpec[]) => {
				sortKeys = keys;
			}}
		/>
	</div>

	{#if error !== null}
		<p class="error" role="alert">{error}</p>
	{/if}

	<div class="actions">
		<button type="button" class="primary" disabled={!complete || saving} onclick={save}>
			{#if initial !== undefined}
				{saving ? 'Saving…' : 'Save changes'}
			{:else}
				{saving ? 'Creating…' : 'Create view'}
			{/if}
		</button>
		<a class="cancel" href={initial !== undefined ? viewHref(initial.id) : '/'}>Cancel</a>
		{#if initial !== undefined}
			<button
				type="button"
				class="delete"
				disabled={deleting || saving}
				bind:this={deleteButton}
				onclick={() => (confirmingDelete = true)}
			>
				{deleting ? 'Deleting…' : 'Delete view'}
			</button>
		{/if}
	</div>
</div>

{#if initial !== undefined && confirmingDelete && deleteButton !== undefined}
	{@const viewId = initial.id}
	<ConfirmDialog
		anchor={deleteButton}
		title="Delete view '{viewId}'?"
		body="This removes the view from views.yaml."
		confirmLabel="Delete"
		destructive
		onconfirm={() => {
			confirmingDelete = false;
			void deleteView(viewId);
		}}
		oncancel={() => (confirmingDelete = false)}
	/>
{/if}

<style>
	.view-form {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		max-width: 40rem;
		padding: var(--space-4);
	}

	h1 {
		font-size: var(--text-lg);
		margin: 0;
	}

	.row {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	.label {
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--color-fg-muted);
	}

	input[type='text'],
	select {
		padding: 0.25rem var(--space-2);
		background-color: var(--color-bg);
		color: var(--color-fg);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-sm);
		font-size: var(--text-sm);
	}

	.checks {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.check {
		display: inline-flex;
		align-items: center;
		gap: 0.25rem;
		font-size: var(--text-sm);
	}

	.cross-cutting-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding-top: var(--space-2);
		border-top: 1px solid var(--color-border);
	}

	.actions {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		padding-top: var(--space-2);
	}

	.primary {
		background-color: var(--color-accent);
		color: var(--color-accent-fg);
		border: 1px solid var(--color-accent);
		border-radius: var(--radius-sm);
		padding: 0.35rem var(--space-4);
		font-size: var(--text-sm);
		font-weight: 600;
		cursor: pointer;
	}

	.primary:disabled {
		opacity: 0.5;
		cursor: default;
	}

	.cancel {
		color: var(--color-fg-muted);
		font-size: var(--text-sm);
	}

	/* The destructive action sits apart from Save and Cancel, at the far
	   end of the row, and reads as a quiet link until it is pointed at. */
	.delete {
		margin-left: auto;
		background: none;
		border: none;
		padding: 0;
		color: var(--color-fg-muted);
		font-size: var(--text-sm);
		cursor: pointer;
	}

	.delete:hover {
		color: var(--color-error-fg);
		text-decoration: underline;
	}

	.delete:disabled {
		opacity: 0.5;
		cursor: default;
	}

	.roles {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr));
		gap: var(--space-3);
	}

	.hint {
		color: var(--color-fg-muted);
		font-size: var(--text-sm);
		margin: 0;
	}

	.error {
		color: var(--color-error-fg);
		background-color: var(--color-error-bg);
		padding: var(--space-2);
		border-radius: var(--radius-sm);
		font-size: var(--text-sm);
		margin: 0;
	}
</style>
