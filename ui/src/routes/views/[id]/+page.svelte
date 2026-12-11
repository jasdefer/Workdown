<!--
  Single-view page: the head (the view's quick filter when it has one,
  and the link to the view's form), the
  diagnostic banner, the color legend when the view's tints have a
  stated meaning, then the `<ViewRenderer>` which dispatches on
  `data.result.data.view.type`. Everything that defines the view (its
  kind, display roles, filter, sort) is edited in the form, not here.
  `?item=...` in the URL opens that item's
  detail and makes it the selected one, so the view marks it. Where the
  detail opens is the reader's placement: the centered modal
  (`ItemDialog`) or a panel docked beside the whole page (`ItemPanel`),
  switched from the detail's own header.

  The item param is read here, not in `load()`: opening or closing an
  item changes only the query param, and a load that depended on it
  would refetch and re-render the whole view before the detail even
  started loading. The view's load depends on the view id and the quick
  filter's pick only.
-->
<script lang="ts">
	import { goto, invalidateAll } from '$app/navigation';
	import { page } from '$app/state';
	import type { PageData } from './$types';
	import DiagnosticBanner from '$lib/ui/DiagnosticBanner.svelte';
	import type { QuickFilterPick } from '$lib/api/generated/QuickFilterPick';
	import ColorLegend from '$lib/views/ColorLegend.svelte';
	import QuickFilterBar from '$lib/views/QuickFilterBar.svelte';
	import { savePick } from '$lib/views/quickFilter';
	import { openItemOf, withoutItem, withPick } from '$lib/views/viewPageQuery';
	import ViewRenderer from '$lib/views/ViewRenderer.svelte';
	import { viewHref } from '$lib/views/viewLink';
	import { placementStore } from '$lib/stores/placement.svelte';
	import { selectionStore } from '$lib/stores/selection.svelte';
	import ItemDialog from './ItemDialog.svelte';
	import ItemPanel from './ItemPanel.svelte';

	let { data }: { data: PageData } = $props();

	const itemId = $derived(openItemOf(page.url.searchParams));

	// The open item follows the URL; leaving the page (or the param)
	// clears it, and the store keeps it as the last opened.
	$effect(() => {
		selectionStore.setOpen(itemId);
		return () => {
			selectionStore.setOpen(null);
		};
	});

	// Closing the detail drops `?item=` and keeps the rest of the query
	// (the quick filter's pick); the param is read above, so this
	// unmounts the chrome without touching the view's data.
	function closeDetail(): void {
		void goto(`${viewHref(data.viewId)}${withoutItem(page.url.search)}`, {
			keepFocus: true,
			noScroll: true
		});
	}

	// A click in the quick filter: the pick goes into the URL, so this
	// narrowing has an address, and into this browser's memory, so the
	// view opens on it next time. Only this click is remembered; a pick
	// that merely arrived in a link is not.
	function pickQuickFilter(pick: QuickFilterPick): void {
		savePick(data.viewId, pick);
		void goto(withPick(page.url.search, pick), { keepFocus: true, noScroll: true });
	}

	function onmutate(): void {
		void invalidateAll();
	}

	// The open item is gone: leaving `?item=` reloads the view, which no
	// longer holds it.
	function ondeleted(): void {
		void goto(`${viewHref(data.viewId)}${withoutItem(page.url.search)}`, {
			keepFocus: true,
			noScroll: true,
			invalidateAll: true
		});
	}
</script>

<!-- Every link in here that opens an item (`itemHref`) only swaps the
     detail: scroll and focus stay put, as they do for `openItem`. -->
<div class="view-layout" data-sveltekit-noscroll data-sveltekit-keepfocus>
	<div class="view-page">
		<div class="view-head">
			{#if data.result.data?.quick_filter}
				<QuickFilterBar quickFilter={data.result.data.quick_filter} onpick={pickQuickFilter} />
			{/if}
			<a class="head-action" href={`${viewHref(data.viewId)}/edit`}>Edit view</a>
		</div>

		<DiagnosticBanner
			diagnostics={data.result.diagnostics}
			viewData={data.result.data?.view}
			currentViewId={data.viewId}
		/>

		{#if data.result.data}
			{#if data.result.data.color_legend}
				<ColorLegend legend={data.result.data.color_legend} />
			{/if}
			<div class="view-body">
				<ViewRenderer data={data.result.data.view} />
			</div>
		{:else}
			<div class="view-empty">
				<p>This view can't render. See the diagnostics above for details.</p>
			</div>
		{/if}
	</div>

	{#if itemId && placementStore.value === 'side'}
		<ItemPanel {itemId} onclose={closeDetail} {onmutate} {ondeleted} />
	{/if}
</div>

{#if itemId && placementStore.value === 'dialog'}
	<ItemDialog {itemId} onclose={closeDetail} {onmutate} {ondeleted} />
{/if}

<style>
	/* A row: the page, and the docked item panel beside it when one is
	   open. The page takes what the panel leaves, so the view shrinks
	   and nothing is covered. */
	.view-layout {
		display: flex;
		gap: var(--space-4);
		flex: 1;
		min-height: 0;
	}

	.view-page {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		flex: 1;
		min-width: 0;
		min-height: 0;
	}

	/* The head's first row: what a reader does with the view on the left
	   (its quick filter), its one authoring link on the right. */
	.view-head {
		display: flex;
		align-items: flex-start;
		gap: var(--space-3);
	}

	.head-action {
		margin-left: auto;
		flex-shrink: 0;
		color: var(--color-fg-muted);
		font-size: var(--text-sm);
		text-decoration: none;
	}

	.head-action:hover {
		color: var(--color-fg);
		text-decoration: underline;
	}

	.view-body {
		flex: 1;
		min-height: 0;
		display: flex;
		flex-direction: column;
	}

	.view-empty {
		padding: var(--space-6);
		border: 1px dashed var(--color-border);
		border-radius: var(--radius-md);
		color: var(--color-fg-muted);
		text-align: center;
	}
</style>
