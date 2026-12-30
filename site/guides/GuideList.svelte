<script>
	import { _ } from 'svelte-i18n';
	import { ArrowRight } from '@lucide/svelte';
	import guides from 'virtual:guides';
	import GuideByline from './GuideByline.svelte';
	import SiteHeader from '../SiteHeader.svelte';
	import SiteFooter from '../SiteFooter.svelte';
</script>

<SiteHeader home="../"/>

<main id="main" class="guide-index">
	<header>
		<h1>{$_('website.guides')}</h1>
		<p>{$_('website.guides_intro')}</p>
	</header>
	<ul>
		{#each guides as guide}
			<li>
				{#if guide.image}<div class="guide-thumbnail"><img src={guide.image} alt=""/></div>{/if}
				<div class="guide-summary">
					<h2><a href={`${guide.slug}/`}>{guide.title}</a></h2>
					<p>{guide.description}</p>
					<div class="guide-meta">
						<GuideByline {guide}/>
						<ArrowRight size={18}/>
					</div>
				</div>
			</li>
		{/each}
	</ul>
</main>

<SiteFooter/>
