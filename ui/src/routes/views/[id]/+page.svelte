<!--
  Single-view page: the head (the link to the view's form), the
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
  started loading. The view's load depends on the view id only.
-->
<script lang="ts">
	import { goto, invalidateAll } from '$app/navigation';
	import { page } from '$app/state';
	import type { PageData } from './$types';
	import DiagnosticBanner from '$lib/ui/DiagnosticBanner.svelte';
	import ColorLegend from '$lib/views/ColorLegend.svelte';
	import ViewRenderer from '$lib/views/ViewRenderer.svelte';
	import { viewHref } from '$lib/views/viewLink';
	import { placementStore } from '$lib/stores/placement.svelte';
	import { selectionStore } from '$lib/stores/selection.svelte';
	import ItemDialog from './ItemDialog.svelte';
	import ItemPanel from './ItemPanel.svelte';

	let { data }: { data: PageData } = $props();

	const itemId = $derived(page.url.searchParams.get('item'));

	// The open item follows the URL; leaving the page (or the param)
	// clears it, and the store keeps it as the last opened.
	$effect(() => {
		selectionStore.setOpen(itemId);
		return () => {
			selectionStore.setOpen(null);
		};
	});

	// Closing the detail drops `?item=`; the param is read above, so
	// this unmounts the chrome without touching the view's data.
	function closeDetail(): void {
		void goto(viewHref(data.viewId), { keepFocus: true, noScroll: true });
	}

	function onmutate(): void {
		void invalidateAll();
	}
</script>

<!-- Every link in here that opens an item (`itemHref`) only swaps the
     detail: scroll and focus stay put, as they do for `openItem`. -->
<div class="view-layout" data-sveltekit-noscroll data-sveltekit-keepfocus>
	<div class="view-page">
		<div class="view-head">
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
		<ItemPanel {itemId} onclose={closeDetail} {onmutate} />
	{/if}
</div>

{#if itemId && placementStore.value === 'dialog'}
	<ItemDialog {itemId} onclose={closeDetail} {onmutate} />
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
	   (nothing yet), its one authoring link on the right. */
	.view-head {
		display: flex;
		justify-content: flex-end;
		gap: var(--space-3);
	}

	.head-action {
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
