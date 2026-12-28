const chosen = localStorage.getItem('theme')
document.documentElement.classList.add('scripted')
if (chosen) document.documentElement.dataset.theme = chosen
