<!--
  The item editing surface, shared by the item dialog, the docked item
  panel and the standalone `/items/:id` page. Self-sufficient: given an
  id it fetches
  the item (`GET /api/items/:id`) and the schema (once, cached), renders
  a per-field editor for every schema field, and shows the body
  read-only.

  Two areas: the frontmatter fields and the Markdown body. Laid out by
  the host's width (a size container), not the window's: side by side
  with the body the wider column when there is room, the fields staying
  in view while a long body scrolls; stacked otherwise. The dialog and
  the standalone page therefore share one layout rule.

  Fields the schema marks `collapsed: true` sit behind one "Show N more
  fields" row at the end of the fields column, closed every time an item
  is opened and opened by a save whose warnings name one of them
  (`collapsedFields.ts`). Once open they are editors like any other.

  A field a fill mechanism is responsible for carries an origin badge
  next to its name: the mechanism that derived the value, `written`
  where a hand-written value overrides it, or the mechanism with "no
  value" (`valueOrigin.ts`). An override also offers the way back,
  which unsets the field so the mechanism applies again.

  Each field edit POSTs through `api.setField` and, on success, refetches
  the item so computed/cascading values reflect reality. Hard failures
  show an inline error; save-with-warning successes show the returned
  diagnostics — the file was still written. Saving never takes the form
  away: the editors stay enabled and mounted through the save and the
  refetch, so tabbing on to the next field and typing works.

  Besides a save, the item is fetched on two occasions, each with its
  own trigger: another item is shown (the form empties and loads), and
  the project's files changed (`projectChanges.ts`; the values are
  replaced in place). The second is how an edit made elsewhere shows
  up, and it is the same in every host. The host's own data, the view
  behind a dialog, is reloaded by the same file-change ping and needs
  no word from here.

  References to other items are links: `[[id]]` and `[text](id.md)` in
  the body, and a follow row under each link/links field next to its
  picker. Where a link leads is the host's call (`hrefFor`): the dialog
  swaps its item, the standalone page navigates. A reference to an id
  no item has is shown as dead text, not a 404 (`bodyLinks.ts`).

  Deleting is offered in the header and confirmed in
  `DeleteItemDialog`. Once the item is gone the editor has nothing left
  to show, so where the reader lands is the host's call (`ondeleted`):
  the dialog and the panel close, the standalone page leaves.
-->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Diagnostic } from '$lib/api/generated/Diagnostic';
	import type { FieldMutation } from '$lib/api/generated/FieldMutation';
	import type { FieldValue } from '$lib/api/generated/FieldValue';
	import type { ItemDetail } from '$lib/api/generated/ItemDetail';
	import {
		itemLinkExtension,
		missingTitle,
		referenceOfId,
		type ItemLinkResolver
	} from '$lib/items/bodyLinks';
	import { foldLabel, foldOpensFor } from '$lib/items/collapsedFields';
	import DeleteItemDialog from '$lib/items/DeleteItemDialog.svelte';
	import { originBadge, type OriginBadge } from '$lib/items/valueOrigin';
	import { onProjectChange } from '$lib/stores/projectChanges';
	import { schemaStore } from '$lib/stores/schema.svelte';
	import TimerSlot from '$lib/timer/TimerSlot.svelte';
	import DiagnosticList from '$lib/ui/DiagnosticList.svelte';
	import Markdown from '$lib/ui/Markdown.svelte';
	import { stringsOf } from '$lib/values/fieldValue';
	import { specOfFieldSchema } from '$lib/values/valueSpec';
	import ValueEditor from '$lib/values/ValueEditor.svelte';
	import { prettifyId } from '$lib/views/prettify';

	interface Props {
		itemId: string;
		/** The href that opens another item from this host. */
		hrefFor: (id: string) => string;
		/** Called once the item was deleted: the host takes the reader away. */
		ondeleted: () => void;
	}

	let { itemId, hrefFor, ondeleted }: Props = $props();

	let item = $state<ItemDetail | null>(null);
	let loadError = $state<string | null>(null);
	let actionError = $state<string | null>(null);
	let warnings = $state<Diagnostic[]>([]);
	// The fold over the collapsed fields: closed on every open, no memory.
	let foldOpen = $state(false);
	let confirmingDelete = $state(false);

	// Fetches into place: what is shown stays until the answer is in, so a
	// refresh after a save replaces values under the editors instead of
	// rebuilding them, and whoever is typing in the next field keeps the
	// cursor. An answer for an item the editor has left is dropped.
	async function loadItem(id: string): Promise<void> {
		const result = await api.getItem(id);
		if (id !== itemId) return;
		if (result.data !== undefined) {
			item = result.data;
			loadError = null;
		} else if (result.status === 404) {
			loadError = `Item '${id}' not found.`;
		} else {
			loadError = result.error ?? 'Failed to load item.';
		}
	}

	// The id as a value: a host that hands over the same id again (the
	// standalone page does, each time its data is reloaded) has not
	// switched items, and what reads this is not told.
	const shownId = $derived(itemId);

	// Another item is shown: empty the form and fetch; ensure the schema
	// is loaded. The fold closes with the switch, so a new item starts
	// folded, and without the error or the warnings of the one before. Only the id triggers this: the schema load reads the
	// store's state, and tracking that would fetch the item again on
	// every schema reload, the one after a deletion included, when the
	// item is gone.
	$effect(() => {
		const id = shownId;
		untrack(() => {
			void schemaStore.load();
			item = null;
			loadError = null;
			// What the last save on the item before reported is not this
			// item's to show.
			actionError = null;
			warnings = [];
			foldOpen = false;
			void loadItem(id);
		});
	});

	// The project's files changed, by this form's own save or by anyone
	// else: fetch the item shown into place. Never empties the form, or
	// each save would take the editors and the focus away.
	onMount(() => onProjectChange(() => void loadItem(itemId)));

	function valueOf(name: string): FieldValue | null {
		return item?.fields.find((field) => field.name === name)?.value ?? null;
	}

	// The origin badge for a field; `null` for a plain one.
	function badgeOf(name: string): OriginBadge | null {
		return originBadge(item?.derivations.find((derivation) => derivation.field === name));
	}

	// A cleared optional value unsets the field; everything else is an
	// absolute replace. The append/remove/toggle ops exist on the wire for
	// the CLI; the editors hand over whole values.
	function mutationFor(value: FieldValue | null): FieldMutation {
		return value === null ? { op: 'unset' } : { op: 'replace', value };
	}

	// Saves run one after another in the order they were made, and the
	// editors stay enabled meanwhile: leaving a field saves it, and the
	// field the reader moved on to must not lose its focus to that save.
	// The item is fixed when the edit is made, so one made while leaving
	// for another item still lands on the item it was made on.
	let saves: Promise<void> = Promise.resolve();
	function commit(field: string, mutation: FieldMutation): void {
		const id = itemId;
		saves = saves.then(() => save(id, field, mutation));
	}

	async function save(id: string, field: string, mutation: FieldMutation): Promise<void> {
		const result = await api.setField(id, field, mutation);
		// The reader is on another item by now: its editor has nothing to
		// show for this save.
		if (id !== itemId) return;
		if (result.error !== undefined) {
			actionError = result.error;
			return;
		}
		actionError = null;
		warnings = result.diagnostics;
		if (foldOpensFor(warnings, collapsedNames)) foldOpen = true;
		await loadItem(id);
	}

	// The item index (link pickers, body links) names the deleted items
	// until it is fetched again.
	function deleted(): void {
		confirmingDelete = false;
		void schemaStore.reload();
		ondeleted();
	}

	// `id` is the immutable identity (shown as the header), not an editor.
	const editableFields = $derived(schemaStore.fields.filter((field) => field.name !== 'id'));
	const shownFields = $derived(editableFields.filter((field) => !field.collapsed));
	const collapsedFields = $derived(editableFields.filter((field) => field.collapsed));
	const collapsedNames = $derived(new Set(collapsedFields.map((field) => field.name)));
	// Collapsed fields follow the shown ones once unfolded, each group in
	// schema order, so a field never changes place while the fold toggles.
	const visibleFields = $derived(foldOpen ? [...shownFields, ...collapsedFields] : shownFields);

	// How a reference resolves here: which ids exist, and where the host
	// sends a live one.
	const linkResolver = $derived<ItemLinkResolver>({
		knownIds: schemaStore.itemIds,
		hrefFor
	});
	const bodyExtensions = $derived([itemLinkExtension(linkResolver)]);
</script>

<div
	class="item-editor"
	class:tinted={item !== null && item.background !== null}
	style:--item-color={item?.background}
>
	<header>
		<div class="identity">
			<h2>{prettifyId(itemId)}</h2>
			<code>{itemId}</code>
		</div>
		{#if item !== null}
			<button type="button" class="delete" onclick={() => (confirmingDelete = true)}>
				Delete
			</button>
		{/if}
	</header>

	{#if confirmingDelete}
		<DeleteItemDialog {itemId} oncancel={() => (confirmingDelete = false)} ondeleted={deleted} />
	{/if}

	<!-- The timer's fixed slot: same place on every item regardless of
	     schema, shared by the dialog and the standalone page. -->
	<TimerSlot {itemId} />

	{#if loadError}
		<p class="error">{loadError}</p>
	{:else if item === null}
		<p class="muted">Loading…</p>
	{:else}
		{#if actionError}
			<p class="error" role="alert">{actionError}</p>
		{/if}

		<DiagnosticList diagnostics={warnings} label="Warnings from the last change" />

		<div class="areas">
			<div class="fields card">
				<dl class="field-grid">
					{#each visibleFields as field (field.name)}
						{@const badge = badgeOf(field.name)}
						<dt>
							<span
								class="field-name"
								class:has-help={field.description !== null}
								title={field.description}>{field.name}</span
							>
							{#if field.required}<span class="req" title="required">*</span>{/if}
							{#if badge}
								<span class="note" class:override={badge.state === 'overridden'} title={badge.title}
									>{badge.label}</span
								>
							{/if}
						</dt>
						<dd>
							<ValueEditor
								spec={specOfFieldSchema(field)}
								value={valueOf(field.name)}
								items={schemaStore.items}
								palette={schemaStore.palette}
								resourceOptions={schemaStore.resourceOptions(field)}
								onchange={(value: FieldValue | null) => {
									commit(field.name, mutationFor(value));
								}}
							/>
							{#if badge?.restoreLabel}
								<button
									type="button"
									class="quiet-action"
									onclick={() => {
										commit(field.name, { op: 'unset' });
									}}
								>
									{badge.restoreLabel}
								</button>
							{/if}
							{#if field.resource}<small class="muted">values from “{field.resource}”</small>{/if}
							{#if field.field_type === 'link' || field.field_type === 'links'}
								{@const targets = stringsOf(valueOf(field.name))}
								{#if targets.length > 0}
									<!-- The picker edits the value; this row follows it. Labels
									     match the picker and the table: a live reference by its
									     prettified id, a dead one by the raw id it fails on. -->
									<nav class="follow" aria-label="Open {field.name}">
										{#each targets as id (id)}
											{@const reference = referenceOfId(id, linkResolver)}
											{@const label = prettifyId(id)}
											{#if reference.kind === 'item'}
												<a class="item-link" href={reference.href} title="Open {id}">{label}</a>
											{:else}
												<span class="item-link dead" title={missingTitle(id)}>{id}</span>
											{/if}
										{/each}
									</nav>
								{/if}
							{/if}
						</dd>
					{/each}
				</dl>
				{#if collapsedFields.length > 0}
					<!-- Closed: the shown fields and this row. Open: the collapsed
					     fields follow the shown ones, this row moves below them. -->
					<button
						type="button"
						class="quiet-action"
						aria-expanded={foldOpen}
						onclick={() => (foldOpen = !foldOpen)}
					>
						{foldLabel(collapsedFields.length, foldOpen)}
					</button>
				{/if}
			</div>

			<section class="body card">
				<h3>Description</h3>
				{#if item.body.trim().length > 0}
					<Markdown content={item.body} extensions={bodyExtensions} />
				{:else}
					<p class="muted">No description. Edit the body in your editor.</p>
				{/if}
			</section>
		</div>
	{/if}
</div>

<style>
	.item-editor {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-3);
	}

	.identity {
		display: flex;
		flex-direction: column;
		gap: 0.15rem;
		min-width: 0;
	}

	/* Quiet until pointed at: present on every item, rarely the reason
	   the item was opened. */
	.delete {
		flex: none;
		background: none;
		border: 1px solid var(--color-border);
		border-radius: var(--radius-sm);
		padding: 0.2rem var(--space-2);
		font-size: var(--text-sm);
		color: var(--color-fg-muted);
		cursor: pointer;
	}

	.delete:hover,
	.delete:focus-visible {
		color: var(--color-danger);
		border-color: var(--color-danger);
	}

	h2 {
		font-size: var(--text-lg);
		font-weight: 600;
		margin: 0;
	}

	header code {
		font-family: var(--font-mono);
		font-size: 0.8em;
		color: var(--color-fg-muted);
	}

	.card {
		/* `--card-bg` is the hook the item's `color` field fills via the
		   `tinted` class below; defaults to the neutral card surface. */
		background: var(--card-bg, var(--color-card));
		border: 1px solid var(--color-border);
		border-radius: var(--radius-md);
		box-shadow: var(--shadow-sm);
		padding: var(--space-4);
	}

	/* Stripe + tint — the same treatment as board cards and table rows,
	   so an item reads as its color on every surface. The global
	   `.tinted` wash (base.css) mixes into the raised card surface here
	   (not the page background) and flows to both card surfaces through
	   the --card-bg hook; the stripe carries the full-strength hue. */
	.item-editor.tinted {
		--tint-base: var(--color-card);
		--card-bg: var(--tint-wash);
	}

	.item-editor.tinted .card {
		border-left: 4px solid var(--item-color);
	}

	.areas {
		display: grid;
		gap: var(--space-3);
		align-items: start;
	}

	/* Side by side once the host is wide enough for a column of fields
	   beside a readable body; the fields stick while the body scrolls,
	   so an edit never means scrolling back up past the description. */
	@container (min-width: 52rem) {
		.areas {
			grid-template-columns: minmax(20rem, 2fr) 3fr;
		}

		.fields {
			position: sticky;
			top: 0;
		}
	}

	.fields {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.field-grid {
		display: grid;
		grid-template-columns: minmax(6rem, 9rem) 1fr;
		gap: var(--space-2) var(--space-3);
		margin: 0;
		align-items: start;
	}

	/* The fold row and the way back from an override read as quiet
	   links, not buttons: they reveal or restore what is already there. */
	.quiet-action {
		align-self: flex-start;
		background: none;
		border: 0;
		padding: 0;
		font: inherit;
		font-size: var(--text-sm);
		color: var(--color-fg-muted);
		cursor: pointer;
	}

	.quiet-action:hover,
	.quiet-action:focus-visible {
		color: var(--color-fg);
		text-decoration: underline;
	}

	dt {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0.25rem;
		font-size: var(--text-sm);
		color: var(--color-fg-muted);
		padding-top: 0.3rem;
	}

	dd {
		margin: 0;
		display: flex;
		flex-direction: column;
		gap: 0.15rem;
	}

	.field-name.has-help {
		text-decoration: underline dotted;
		text-underline-offset: 2px;
		cursor: help;
	}

	.req {
		color: var(--color-error-fg);
	}

	.follow {
		display: flex;
		flex-wrap: wrap;
		gap: 0.15rem var(--space-2);
		font-size: var(--text-sm);
	}

	.note {
		font-size: 0.7em;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--color-fg-muted);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-sm);
		padding: 0 0.25rem;
		cursor: help;
	}

	/* A hand-written value standing in for a mechanism is the state to
	   notice; a derived one is the quiet default. */
	.note.override {
		color: var(--color-fg);
		border-style: dashed;
	}

	.body h3 {
		font-size: var(--text-sm);
		font-weight: 600;
		margin: 0 0 var(--space-1);
	}

	.muted {
		color: var(--color-fg-muted);
		font-size: var(--text-sm);
	}

	.error {
		color: var(--color-error-fg);
		font-size: var(--text-sm);
	}
</style>
