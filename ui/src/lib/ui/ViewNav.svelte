<!--
  In-app view switcher in the app header: one link per configured view.
  The dominant workflow is flipping between a couple of views, so the
  list stays always-visible (no detour through a home page) and the
  current view is highlighted as a filled pill.

  A project with many views puts them into sections (`section:` on the
  view): the views of a section share one pill that opens a menu
  (`ViewSectionMenu`), so the row stays short. Views the project flips
  between all day are left without a section and stay one click away.
  What is listed and in which order is `viewNavEntries`.

  Renders nothing when no views are configured — an empty switcher is
  noise, and the project may simply have none yet.

  Active detection uses `page.params.id` (the matched `/views/[id]`
  segment, already decoded) rather than comparing pathnames, so it stays
  correct regardless of id encoding and is empty on non-view pages.
-->
<script lang="ts">
	import { page } from '$app/state';
	import type { ViewSummary } from '$lib/api/generated/ViewSummary';
	import { viewLabel } from '$lib/views/prettify';
	import { viewHref } from '$lib/views/viewLink';
	import Chip from '$lib/ui/Chip.svelte';
	import ViewKindIcon from '$lib/ui/ViewKindIcon.svelte';
	import ViewSectionMenu from '$lib/ui/ViewSectionMenu.svelte';
	import { viewNavEntries } from '$lib/ui/viewNavEntries';

	interface Props {
		views: ViewSummary[];
	}

	let { views }: Props = $props();

	let activeId = $derived(page.params.id);
	let creating = $derived(page.url.pathname === '/views/new');
	let entries = $derived(viewNavEntries(views));
</script>

<nav class="view-nav" aria-label="Views">
	{#each entries as entry (entry.type === 'view' ? `view:${entry.view.id}` : `section:${entry.name}`)}
		{#if entry.type === 'section'}
			<ViewSectionMenu name={entry.name} views={entry.views} {activeId} />
		{:else if entry.type === 'view'}
			<!-- Spelled out rather than a bare `:else`: the lint's Svelte
			     parser only narrows `entry` on an explicit comparison. -->
			{@const view = entry.view}
			{@const isActive = view.id === activeId}
			<a class="view-link" href={viewHref(view.id)} aria-current={isActive ? 'page' : undefined}>
				<Chip active={isActive} interactive>
					<span class="link-content">
						<ViewKindIcon kind={view.kind} />
						{viewLabel(view)}
					</span>
				</Chip>
			</a>
		{/if}
	{/each}

	<!-- The "Create view" entry point deferred by app-shell-navigation. -->
	<a class="view-link" href="/views/new" aria-current={creating ? 'page' : undefined}>
		<Chip active={creating} interactive>
			<span class="link-content">＋ New view</span>
		</Chip>
	</a>
</nav>

<style>
	/* `display: contents` dissolves the <nav> box so its view links
	   become direct items of the header's flex-wrap row. They then flow
	   inline after the brand and wrap onto additional rows individually,
	   rather than the whole nav dropping below the brand as one block.
	   The <nav> landmark + aria-label are preserved for assistive tech. */
	.view-nav {
		display: contents;
	}

	.view-link {
		text-decoration: none;
		border-radius: var(--radius-full);
	}

	.link-content {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
	}
</style>
