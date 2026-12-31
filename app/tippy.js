import { default as tippyJS, followCursor, sticky } from 'tippy.js';
import 'tippy.js/dist/tippy.css';

// Tooltips outside an open modal dialog would render under it.
tippyJS.setDefaultProps({ appendTo: reference => reference.closest('dialog') ?? document.body });

function updateTippy(node, content, follow) {
	if (!node) return;
	if (node._tippy) node._tippy.destroy();
	if (content) {
		tippyJS(node,
			follow ? {
				content,
				followCursor: true,
				plugins: [followCursor],
				interactive: false,
			} : {
				content,
				interactive: false,
			}
		);
	}
}

export function tippy(node, content) {
	updateTippy(node, content, false);
	return {
		update(content) {
			updateTippy(node, content, false);
		}
	};
};

export function tippySticky(node, content) {
	const instance = tippyJS(/** @type {Element} */ (node), { content, sticky: 'reference', plugins: [sticky] });
	return {
		update: value => instance.setContent(value),
		destroy: () => instance.destroy(),
	};
}

export function tippyFollow(node, content) {
	updateTippy(node, content, true);
	return {
		update(content) {
			updateTippy(node, content, true);
		}
	};
};
