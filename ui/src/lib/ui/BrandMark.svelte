<!--
  The logo: Workdown's bracket frame around a square slot.

  Without a project logo the slot holds Workdown's own W, and the whole
  mark is one file (`logo.svg`, also the default tab icon). With one,
  the frame is drawn alone and the project's image is laid into the
  slot. The slot's place and size repeat the frame's geometry: on the
  64-unit canvas the brackets leave a 30-unit square starting at 17.

  The project's file is shown as an `<img>` and never put into the page
  as markup: an SVG from the project's repository can carry scripts,
  and an image does not run them. If it fails to load (the file went
  away after the server started), the mark falls back to Workdown's own.
-->
<script lang="ts">
	import logo from '$lib/assets/logo.svg';
	import frame from '$lib/assets/logo-frame.svg';
	import { PROJECT_LOGO_URL } from '$lib/api/client';

	interface Props {
		/** Whether the project has a logo of its own to put in the slot. */
		projectLogo: boolean;
	}

	let { projectLogo }: Props = $props();

	let loadFailed = $state(false);
	const showProjectLogo = $derived(projectLogo && !loadFailed);
</script>

<span class="mark" aria-hidden="true">
	{#if showProjectLogo}
		<img class="whole" src={frame} alt="" />
		<img
			class="slot"
			src={PROJECT_LOGO_URL}
			alt=""
			onerror={() => {
				loadFailed = true;
			}}
		/>
	{:else}
		<img class="whole" src={logo} alt="" />
	{/if}
</span>

<style>
	.mark {
		position: relative;
		display: inline-block;
		width: 1.5rem;
		height: 1.5rem;
		flex-shrink: 0;
	}

	.whole {
		display: block;
		width: 100%;
		height: 100%;
	}

	/* 17 of 64 units in from each edge, 30 of 64 wide. */
	.slot {
		position: absolute;
		top: 26.5625%;
		left: 26.5625%;
		width: 46.875%;
		height: 46.875%;
		object-fit: contain;
	}
</style>
