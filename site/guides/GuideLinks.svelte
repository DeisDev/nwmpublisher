<script>
	export let guides;
	// Relative path to the guides folder.
	export let base;
</script>

<ul class="guide-links">
	{#each guides as guide}
		<li>
			<a href={`${base}${guide.slug}/`}>{guide.title}</a>
			<p>{guide.description}</p>
		</li>
	{/each}
</ul>
