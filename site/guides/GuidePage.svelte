<script>
	import { _ } from 'svelte-i18n';
	import { ArrowLeft, Download } from '@lucide/svelte';
	import guides from 'virtual:guides';
	import CodeBlock from '../CodeBlock.svelte';
	import GuideByline from './GuideByline.svelte';
	import GuideLinks from './GuideLinks.svelte';
	import SiteHeader from '../SiteHeader.svelte';
	import SiteFooter from '../SiteFooter.svelte';

	export let guide;

	const others = guides.filter(other => other.slug !== guide.slug);
</script>

<SiteHeader home="../../"/>

<main id="main" class="guide">
	<article>
		<header>
			<a class="text-link" href="../"><ArrowLeft size={16}/>{$_('website.guides')}</a>
			<h1>{guide.title}</h1>
			<GuideByline {guide} links/>
		</header>
		{#if guide.headings.length > 2}
			<nav class="guide-contents" aria-labelledby="contents-title">
				<h2 id="contents-title">{$_('website.on_this_page')}</h2>
				<ul>
					{#each guide.headings as heading}
						<li><a href={`#${heading.id}`}>{@html heading.html}</a></li>
					{/each}
				</ul>
			</nav>
		{/if}
		<div class="guide-body">
			{#each guide.parts as part}
				{#if part.html}{@html part.html}{:else}<CodeBlock code={part.code} copyable={part.copyable}/>{/if}
			{/each}
		</div>
	</article>
	<aside class="guide-app" aria-labelledby="app-title">
		<h2 id="app-title">{$_('website.guide_app_heading')}</h2>
		<p>{$_('website.guide_app_body')}</p>
		<a class="button primary" href="../../#downloads"><Download size={19}/>{$_('website.download')}</a>
	</aside>
	{#if others.length > 0}
		<section aria-labelledby="more-title">
			<h2 id="more-title">{$_('website.more_guides')}</h2>
			<GuideLinks guides={others} base="../"/>
		</section>
	{/if}
</main>

<SiteFooter/>
