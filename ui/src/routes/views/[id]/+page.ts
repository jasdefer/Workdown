// Fetches the view data for /views/[id]. Maps 422/404 to SvelteKit
// `error()` so the route-level `+error.svelte` boundary renders.

import { error } from '@sveltejs/kit';
import { api } from '$lib/api/client';
import { ALL, pickForPage, pickRequestParam, samePick, savePick } from '$lib/views/quickFilter';
import { pickOf } from '$lib/views/viewPageQuery';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ params, url }) => {
	// The quick filter's pick: what the URL says, else what this browser
	// remembers for the view. Only the pick's own parameters are read, so
	// opening an item (`?item=`) does not refetch the view.
	const { pick, remembered } = pickForPage(pickOf(url.searchParams), params.id);
	const result = await api.getView(params.id, pickRequestParam(pick));

	if (result.status === 422) {
		error(422, {
			message: 'The workdown project could not be loaded.',
			diagnostics: result.diagnostics
		});
	}
	if (result.status === 404) {
		error(404, {
			message: `View '${params.id}' is not configured in views.yaml.`,
			diagnostics: result.diagnostics
		});
	}

	// A remembered pick the view no longer offers (the person left the
	// resource list, the quick filter was taken off the view) came back
	// as "all": forget it, so it does not return with a namesake.
	if (remembered && result.data) {
		const applied = result.data.quick_filter?.picked ?? ALL;
		if (!samePick(applied, pick)) savePick(params.id, null);
	}

	return {
		viewId: params.id,
		result
	};
};
