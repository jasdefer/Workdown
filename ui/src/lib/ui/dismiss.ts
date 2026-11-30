// How a small popover in the page closes: on a click outside it, and on
// Escape. One definition for every menu that drops from a button (the
// view navigation's sections, the timer pill, the timer's mode menu), so
// they cannot drift apart.
//
// Call it from an `$effect` while the popover is open and return what it
// returns, so the listeners live exactly as long as the popover does:
//
//     $effect(() => {
//         if (!open) return undefined;
//         return dismissOnOutside(() => container, () => (open = false));
//     });
//
// `inside` names the element whose clicks do not count as outside — the
// popover together with the button that opens it, since that button
// toggles by itself. It is a function because the element is usually a
// `bind:this` that changes over time. Returning `undefined` makes every
// click close the popover, which suits a menu whose entries all end it.
//
// The Escape is marked handled (`preventDefault`), so a docked panel
// around the popover, which also listens for the key, stays open — see
// `DockedPanel`.

export function dismissOnOutside(
	inside: () => Element | null | undefined,
	dismiss: () => void
): () => void {
	const onClick = (event: MouseEvent) => {
		if (event.target instanceof Node && inside()?.contains(event.target) === true) return;
		dismiss();
	};
	const onKeydown = (event: KeyboardEvent) => {
		if (event.key !== 'Escape') return;
		event.preventDefault();
		dismiss();
	};
	document.addEventListener('click', onClick);
	document.addEventListener('keydown', onKeydown);
	return () => {
		document.removeEventListener('click', onClick);
		document.removeEventListener('keydown', onKeydown);
	};
}
