<!--
  One section of the view navigation: a pill that opens a menu of the
  section's views.

  The pill is filled when the current view is one of the section's, and
  names that view beside the section (`Charts: Project stats`), so the
  header says where the reader is without the menu being opened.

  Opens on click, never on hover: a menu that drops over the page while
  the pointer merely crosses the header gets in the way of the view
  below. It closes on choosing a view, on a click or focus move outside,
  and on Escape (which hands focus back to the pill). Arrow keys, Home
  and End move between the entries; ArrowDown on the pill opens the menu
  on its first entry.

  The entries are plain links marked up as a list inside a disclosure,
  not ARIA `menuitem`s: they navigate, so they should stay links to
  assistive tech, open in a new tab on a middle click, and show their
  address on hover.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import type { ViewSummary } from '$lib/api/generated/ViewSummary';
	import { viewLabel } from '$lib/views/prettify';
	import Chip from '$lib/ui/Chip.svelte';
	import ViewKindIcon from '$lib/ui/ViewKindIcon.svelte';

	interface Props {
		/** The section's name, as the views spell it. */
		name: string;
		/** The section's views, in the order the menu lists them. */
		views: ViewSummary[];
		/** The id of the view being shown, if the page is a view. */
		activeId: string | undefined;
	}

	let { name, views, activeId }: Props = $props();

	let open = $state(false);
	let container = $state<HTMLDivElement>();
	let toggle = $state<HTMLButtonElement>();
	let list = $state<HTMLUListElement>();

	const activeView = $derived(views.find((view) => view.id === activeId));

	// Optional chaining rather than a comparison with `undefined`: Svelte
	// sets a `bind:this` back to `null` when the element leaves the page,
	// which is the state the list is in whenever the menu is closed.
	function links(): HTMLAnchorElement[] {
		return [...(list?.querySelectorAll<HTMLAnchorElement>('a') ?? [])];
	}

	async function openOnEntry(position: 'first' | 'last'): Promise<void> {
		open = true;
		await tick();
		const entries = links();
		entries.at(position === 'first' ? 0 : -1)?.focus();
	}

	function closeAndReturnFocus(): void {
		open = false;
		toggle?.focus();
	}

	function onToggleKeydown(event: KeyboardEvent): void {
		if (event.key === 'ArrowDown') {
			event.preventDefault();
			void openOnEntry('first');
		} else if (event.key === 'ArrowUp') {
			event.preventDefault();
			void openOnEntry('last');
		}
	}

	function onContainerKeydown(event: KeyboardEvent): void {
		if (!open) return;
		if (event.key === 'Escape') {
			event.preventDefault();
			closeAndReturnFocus();
			return;
		}
		const entries = links();
		const current = entries.indexOf(document.activeElement as HTMLAnchorElement);
		if (current === -1) return;
		let next: number | null = null;
		if (event.key === 'ArrowDown') next = (current + 1) % entries.length;
		else if (event.key === 'ArrowUp') next = (current - 1 + entries.length) % entries.length;
		else if (event.key === 'Home') next = 0;
		else if (event.key === 'End') next = entries.length - 1;
		if (next === null) return;
		event.preventDefault();
		entries[next]?.focus();
	}

	// Focus leaving the pill and its menu closes the menu — this is what
	// Tab does. `relatedTarget` is where focus goes; `null` means it left
	// the document or landed on something unfocusable, which the pointer
	// handler below covers.
	function onFocusOut(event: FocusEvent): void {
		const destination = event.relatedTarget;
		if (destination instanceof Node && container?.contains(destination) !== true) {
			open = false;
		}
	}

	function onWindowPointerDown(event: PointerEvent): void {
		if (!open) return;
		if (event.target instanceof Node && container?.contains(event.target) === true) return;
		open = false;
	}
</script>

<svelte:window onpointerdown={onWindowPointerDown} />

<div
	class="section-menu"
	bind:this={container}
	onkeydown={onContainerKeydown}
	onfocusout={onFocusOut}
	role="presentation"
>
	<button
		type="button"
		class="section-toggle"
		aria-expanded={open}
		bind:this={toggle}
		onclick={() => (open = !open)}
		onkeydown={onToggleKeydown}
	>
		<Chip active={activeView !== undefined} interactive>
			<span class="toggle-content">
				{#if activeView !== undefined}
					<span class="section-name">{name}:</span>
					{viewLabel(activeView)}
				{:else}
					{name}
				{/if}
				<span class="caret" aria-hidden="true">▾</span>
			</span>
		</Chip>
	</button>

	{#if open}
		<ul class="section-views" bind:this={list} aria-label={`${name} views`}>
			{#each views as view (view.id)}
				<li>
					<a
						class="section-view"
						href={`/views/${encodeURIComponent(view.id)}`}
						aria-current={view.id === activeId ? 'page' : undefined}
						onclick={() => (open = false)}
					>
						<ViewKindIcon kind={view.kind} />
						{viewLabel(view)}
					</a>
				</li>
			{/each}
		</ul>
	{/if}
</div>

<style>
	.section-menu {
		position: relative;
		display: inline-flex;
	}

	/* The button is only the pill's click and focus target; the Chip
	   inside draws it, so it looks like the view links beside it. */
	.section-toggle {
		padding: 0;
		background: none;
		border: none;
		border-radius: var(--radius-full);
		font: inherit;
		color: inherit;
		cursor: pointer;
	}

	.toggle-content {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
	}

	/* On the filled pill the section's name steps back so the view's
	   name, the part that changes, is what reads first. */
	.section-name {
		opacity: 0.75;
	}

	.caret {
		font-size: 0.75em;
	}

	.section-views {
		position: absolute;
		top: calc(100% + var(--space-1));
		left: 0;
		z-index: 20;
		margin: 0;
		padding: var(--space-1);
		list-style: none;
		min-width: 100%;
		width: max-content;
		max-width: min(24rem, calc(100vw - 1rem));
		max-height: min(24rem, calc(100vh - 6rem));
		overflow-y: auto;
		background-color: var(--color-card);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-md);
		box-shadow: var(--shadow-sm);
	}

	.section-view {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-1) var(--space-2);
		border-radius: var(--radius-sm);
		font-size: var(--text-sm);
		color: var(--color-fg);
		text-decoration: none;
		white-space: nowrap;
	}

	.section-view:hover,
	.section-view:focus-visible {
		background-color: var(--color-surface);
	}

	.section-view[aria-current='page'] {
		font-weight: 600;
	}
</style>
