/** Gives a toolbar one tab stop and moves between its `.tool` buttons with the arrow keys, Home, and End. */
export function toolbar(node) {
	let current = null;

	function enabled() {
		return Array.from(node.querySelectorAll('.tool')).filter(tool => !tool.disabled);
	}

	function refresh() {
		const tools = enabled();
		if (!tools.includes(current)) current = tools[0] ?? null;
		for (const tool of node.querySelectorAll('.tool')) tool.tabIndex = tool === current ? 0 : -1;
	}

	function onFocusin(event) {
		const tool = event.target.closest('.tool');
		if (!tool) return;
		current = tool;
		refresh();
	}

	function onKeydown(event) {
		if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
		const tools = enabled();
		const index = tools.indexOf(event.target.closest('.tool'));
		if (index === -1) return;
		const forward = getComputedStyle(node).direction === 'rtl' ? -1 : 1;
		const next = {
			ArrowRight: index + forward,
			ArrowLeft: index - forward,
			Home: 0,
			End: tools.length - 1,
		}[event.key];
		if (next === undefined) return;
		event.preventDefault();
		event.stopPropagation();
		tools[(next + tools.length) % tools.length].focus();
	}

	// Undo and Redo turn on and off while typing, so the tab stop can't stay on a fixed button.
	const observer = new MutationObserver(refresh);
	observer.observe(node, { subtree: true, childList: true, attributeFilter: ['disabled'] });
	node.addEventListener('focusin', onFocusin);
	node.addEventListener('keydown', onKeydown);
	refresh();

	return {
		destroy() {
			observer.disconnect();
			node.removeEventListener('focusin', onFocusin);
			node.removeEventListener('keydown', onKeydown);
		},
	};
}
