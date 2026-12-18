<!--
  The editor for one value of one field type — the write-side mirror of
  the read-side `Cell.svelte`. Dispatched on the type in `spec`, which
  says what the value may be (the type, its allowed values or bounds,
  whether it is required) and nothing about where the value lives: the
  item panel and the create form edit an item's field with it, the
  schema editor edits a field's fixed default with it. Each host builds
  the spec from what it has (`valueSpec.ts`).

  It owns no persistence: on a committed change it calls `onchange` with
  the whole new value, or `null` when an optional value was cleared, and
  the host decides what that means — an item mutation, a draft entry, a
  default. Every change is absolute: collection editors hand over their
  whole new array, which keeps each editor a plain controlled input.

  Editors read their current value straight from the `value` prop and
  keep no copy of it; after the host updates, the new prop flows back
  in. The pickers (selects, checkboxes, swatches) commit per selection
  and hold nothing in between.

  The typed inputs (text, date, number) hold what was typed until it is
  committed: on Enter or on leaving the input. A text input's `change`
  already means that. A date's and a number's fires per step, in the
  middle of an entry, so `deferredCommit.ts` decides for those two.
  Until then the typed text exists only in the input:
  - a `value` that changes meanwhile replaces it, the host's word wins;
  - an input that goes away without being left takes it along. That is
    what Escape in the item dialog or panel does, and it is meant:
    Escape cancels. Closing by a click leaves the input first, and so
    commits.
-->
<script lang="ts">
	import type { FieldValue } from '$lib/api/generated/FieldValue';
	import type { PaletteColor } from '$lib/api/generated/PaletteColor';
	import type { ResourceOption } from '$lib/api/generated/ResourceOption';
	import Chip from '$lib/ui/Chip.svelte';
	import { prettifyId } from '$lib/views/prettify';
	import { afterEvent, UNTOUCHED, type EditEvent } from './deferredCommit';
	import { stringsOf } from './fieldValue';
	import type { ValueSpec } from './valueSpec';

	interface Props {
		spec: ValueSpec;
		value: FieldValue | null;
		/** All item ids — option set for link/links pickers. */
		items: string[];
		/** The built-in color palette — option set for color swatches. */
		palette?: PaletteColor[];
		/**
		 * Entries of the resource backing this field, if any — the option
		 * set for a `resource:`-backed picker. Empty means free text, which
		 * is also what core does when a section is missing or empty.
		 */
		resourceOptions?: ResourceOption[];
		disabled?: boolean;
		/** The whole new value, or `null` when an optional value was cleared. */
		onchange: (value: FieldValue | null) => void;
	}

	let {
		spec,
		value,
		items,
		palette = [],
		resourceOptions = [],
		disabled = false,
		onchange
	}: Props = $props();

	const asArray = $derived(Array.isArray(value) ? (value as string[]) : []);
	const asScalar = $derived(value === null ? '' : String(value));

	const picksFromResource = $derived(
		resourceOptions.length > 0 && (spec.fieldType === 'string' || spec.fieldType === 'list')
	);

	// A stored value the resource no longer lists — a person who left, a
	// typo, an id renamed in resources.yaml. A plain select cannot show it:
	// it would render blank and the next commit would erase it, on exactly
	// the items the server is warning about. So it joins the options,
	// marked, and survives until someone picks something else.
	const strayValues = $derived.by(() => {
		if (!picksFromResource) return [];
		const known = new Set(resourceOptions.map((option) => option.id));
		return stringsOf(value).filter((entry) => !known.has(entry));
	});

	// The current color value resolved to hex — palette names resolve
	// through the served map, hex passes through. Drives the native
	// picker's value and the selected-swatch highlight (a stored hex
	// equal to a palette color selects that swatch too).
	const asHex = $derived.by(() => {
		if (asScalar === '') return null;
		if (asScalar.startsWith('#')) return asScalar;
		return palette.find((entry) => entry.name === asScalar)?.hex ?? null;
	});

	function replace(next: FieldValue): void {
		onchange(next);
	}

	function commitScalar(raw: string, numeric: boolean): void {
		// Clearing an optional value removes it; clearing a required one
		// still hands over the empty value and lets the server warn.
		if (raw === '' && !spec.required) {
			onchange(null);
			return;
		}
		if (numeric) {
			const parsed = Number(raw);
			if (!Number.isNaN(parsed)) replace(parsed);
			return;
		}
		replace(raw);
	}

	// What the date or number input has seen since it was entered. One
	// editor renders one input, so one state serves; nothing renders
	// from it, so it is not reactive.
	let commitState = UNTOUCHED;
	function editEventOf(event: Event): EditEvent | null {
		if (event instanceof KeyboardEvent) return { kind: 'key', key: event.key };
		if (event.type === 'pointerdown') return { kind: 'pointer' };
		if (event.type === 'input') return { kind: 'input' };
		if (event.type === 'change') return { kind: 'change' };
		if (event.type === 'blur') return { kind: 'leave' };
		return null;
	}

	function stepped(domEvent: Event & { currentTarget: HTMLInputElement }): void {
		const event = editEventOf(domEvent);
		if (event === null) return;
		const input = domEvent.currentTarget;
		const numeric = input.type === 'number';
		const decision = afterEvent(commitState, event, input.value, asScalar, !numeric);
		commitState = decision.state;
		if (decision.commit) commitScalar(input.value, numeric);
	}

	function toggleMember(option: string, checked: boolean): void {
		const next = new Set(asArray);
		if (checked) next.add(option);
		else next.delete(option);
		replace([...next]);
	}

	let draft = $state('');
	function addTag(): void {
		const tag = draft.trim();
		if (tag === '') return;
		replace([...asArray, tag]);
		draft = '';
	}
</script>

{#if picksFromResource && spec.fieldType === 'list'}
	<select
		multiple
		size={Math.min(Math.max(resourceOptions.length + strayValues.length, 2), 8)}
		{disabled}
		onchange={(event) => {
			replace([...event.currentTarget.selectedOptions].map((option) => option.value));
		}}
	>
		{#each resourceOptions as option (option.id)}
			<option value={option.id} selected={asArray.includes(option.id)}>{option.label}</option>
		{/each}
		{#each strayValues as stray (stray)}
			<option value={stray} selected>{stray} (unknown)</option>
		{/each}
	</select>
{:else if picksFromResource}
	<select
		{disabled}
		onchange={(event) => {
			commitScalar(event.currentTarget.value, false);
		}}
	>
		{#if !spec.required}<option value="" selected={asScalar === ''}>—</option>{/if}
		{#each resourceOptions as option (option.id)}
			<option value={option.id} selected={asScalar === option.id}>{option.label}</option>
		{/each}
		{#each strayValues as stray (stray)}
			<option value={stray} selected>{stray} (unknown)</option>
		{/each}
	</select>
{:else if spec.fieldType === 'boolean'}
	<input
		type="checkbox"
		checked={value === true}
		{disabled}
		onchange={(event) => {
			replace(event.currentTarget.checked);
		}}
	/>
{:else if spec.fieldType === 'choice'}
	<select
		{disabled}
		onchange={(event) => {
			commitScalar(event.currentTarget.value, false);
		}}
	>
		{#if !spec.required}<option value="" selected={asScalar === ''}>—</option>{/if}
		{#each spec.values as option (option)}
			<option value={option} selected={asScalar === option}>{option}</option>
		{/each}
	</select>
{:else if spec.fieldType === 'multichoice'}
	<div class="options">
		{#each spec.values as option (option)}
			<label class="option">
				<input
					type="checkbox"
					checked={asArray.includes(option)}
					{disabled}
					onchange={(event) => {
						toggleMember(option, event.currentTarget.checked);
					}}
				/>
				{option}
			</label>
		{/each}
	</div>
{:else if spec.fieldType === 'date'}
	<input
		type="date"
		value={asScalar}
		{disabled}
		onpointerdown={stepped}
		onkeydown={stepped}
		oninput={stepped}
		onchange={stepped}
		onblur={stepped}
	/>
{:else if spec.fieldType === 'integer' || spec.fieldType === 'float'}
	<input
		type="number"
		step={spec.fieldType === 'integer' ? '1' : 'any'}
		min={spec.min ?? undefined}
		max={spec.max ?? undefined}
		value={asScalar}
		{disabled}
		onpointerdown={stepped}
		onkeydown={stepped}
		oninput={stepped}
		onchange={stepped}
		onblur={stepped}
	/>
{:else if spec.fieldType === 'link'}
	<select
		{disabled}
		onchange={(event) => {
			commitScalar(event.currentTarget.value, false);
		}}
	>
		<option value="" selected={asScalar === ''}>—</option>
		{#each items as id (id)}
			<option value={id} selected={asScalar === id}>{prettifyId(id)}</option>
		{/each}
	</select>
{:else if spec.fieldType === 'links'}
	<select
		multiple
		size={Math.min(Math.max(items.length, 2), 8)}
		{disabled}
		onchange={(event) => {
			replace([...event.currentTarget.selectedOptions].map((option) => option.value));
		}}
	>
		{#each items as id (id)}
			<option value={id} selected={asArray.includes(id)}>{prettifyId(id)}</option>
		{/each}
	</select>
{:else if spec.fieldType === 'color'}
	<div class="color-editor">
		{#each palette as entry (entry.name)}
			<!-- Clicking a swatch stores the *name* — the human-readable
			     authoring form that tracks future palette tuning. -->
			<button
				type="button"
				class="swatch"
				class:selected={asHex === entry.hex}
				style:background-color={entry.hex}
				title={entry.name}
				aria-label={entry.name}
				aria-pressed={asHex === entry.hex}
				{disabled}
				onclick={() => {
					commitScalar(entry.name, false);
				}}
			></button>
		{/each}
		<!-- The rainbow ring marks this as the any-color picker, so it
		     can't be mistaken for a ninth fixed swatch. -->
		<span class="picker-ring">
			<input
				type="color"
				class="picker"
				title="Pick a custom color"
				aria-label="Pick a custom color"
				value={asHex ?? '#808080'}
				{disabled}
				onchange={(event) => {
					commitScalar(event.currentTarget.value, false);
				}}
			/>
		</span>
		<!-- Free-text entry: a hex code or palette name, committed as
		     typed — the server validates (save-with-warning), same as
		     duration free text. Doubles as the current-value display. -->
		<input
			type="text"
			class="color-text"
			placeholder="#rrggbb or name"
			aria-label="Color as hex or palette name"
			value={asScalar}
			{disabled}
			onchange={(event) => {
				commitScalar(event.currentTarget.value.trim(), false);
			}}
		/>
		{#if asScalar !== '' && !spec.required}
			<button
				type="button"
				class="remove"
				aria-label="Clear color"
				{disabled}
				onclick={() => {
					commitScalar('', false);
				}}>×</button
			>
		{/if}
	</div>
{:else if spec.fieldType === 'list'}
	<div class="tags">
		{#each asArray as tag (tag)}
			<span class="tag">
				<Chip label={tag} />
				<button
					type="button"
					class="remove"
					aria-label={`Remove ${tag}`}
					{disabled}
					onclick={() => {
						replace(asArray.filter((entry) => entry !== tag));
					}}>×</button
				>
			</span>
		{/each}
	</div>
	<input
		type="text"
		placeholder="add value, press Enter"
		bind:value={draft}
		{disabled}
		onkeydown={(event) => {
			if (event.key === 'Enter') {
				event.preventDefault();
				addTag();
			}
		}}
	/>
{:else}
	<!-- string and duration: free text. A resource-backed field lands here
	     too when its section is missing or empty — nothing to pick from,
	     and core isn't validating it either. -->
	<input
		type="text"
		value={asScalar}
		placeholder={spec.fieldType === 'duration' ? 'e.g. 1w 2d' : ''}
		{disabled}
		onchange={(event) => {
			commitScalar(event.currentTarget.value, false);
		}}
	/>
{/if}

<style>
	input[type='text'],
	input[type='number'],
	input[type='date'],
	select {
		width: 100%;
		padding: 0.25rem var(--space-2);
		background-color: var(--color-bg);
		color: var(--color-fg);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-sm);
		font-size: var(--text-sm);
	}

	.options {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.option {
		display: inline-flex;
		align-items: center;
		gap: 0.25rem;
		font-size: var(--text-sm);
	}

	.color-editor {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-1);
	}

	.swatch {
		width: 1.4rem;
		height: 1.4rem;
		padding: 0;
		border: 1px solid var(--color-border);
		border-radius: var(--radius-sm);
		cursor: pointer;
	}

	.swatch.selected {
		outline: 2px solid var(--color-fg);
		outline-offset: 1px;
	}

	.picker-ring {
		display: inline-flex;
		padding: 2px;
		border-radius: var(--radius-sm);
		background: conic-gradient(#ef4444, #eab308, #22c55e, #3b82f6, #a855f7, #ec4899, #ef4444);
	}

	.picker {
		width: 1.2rem;
		height: 1.2rem;
		padding: 0;
		border: none;
		border-radius: 2px;
		background: none;
		cursor: pointer;
	}

	input[type='text'].color-text {
		width: 8.5rem;
		flex: 0 0 auto;
		font-family: var(--font-mono);
		font-size: 0.8em;
	}

	.tags {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1);
		margin-bottom: var(--space-1);
	}

	.tag {
		display: inline-flex;
		align-items: center;
		gap: 0.15rem;
	}

	.remove {
		background: none;
		border: none;
		color: var(--color-fg-muted);
		cursor: pointer;
		font-size: var(--text-sm);
		line-height: 1;
		padding: 0 0.15rem;
	}

	.remove:hover {
		color: var(--color-error-fg);
	}
</style>
