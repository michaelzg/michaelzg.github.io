(function() {
  var root = document.documentElement;
  var themeTransitionFrame = null;

  function readThemeOverride() {
    try {
      return window.localStorage.getItem('theme-override');
    } catch (error) {
      return null;
    }
  }

  function setThemeOverride(value) {
    try {
      window.localStorage.setItem('theme-override', value);
    } catch (error) {
      // Ignore storage failures and keep the in-memory theme.
    }
  }

  function applyTheme(dark, animate) {
    if (animate) {
      if (themeTransitionFrame !== null) {
        window.cancelAnimationFrame(themeTransitionFrame);
      }
      root.classList.add('theme-switching');
    }

    root.classList.toggle('dark', dark);

    var icon = document.getElementById('global-toggle-icon');
    var label = document.getElementById('global-toggle-label');
    if (icon) {
      icon.textContent = dark ? '☀️' : '🌙';
    }
    if (label) {
      label.textContent = dark ? 'Day' : 'Night';
    }

    if (animate) {
      themeTransitionFrame = window.requestAnimationFrame(function() {
        themeTransitionFrame = window.requestAnimationFrame(function() {
          root.classList.remove('theme-switching');
          themeTransitionFrame = null;
        });
      });
    }

    document.dispatchEvent(new CustomEvent('site:themechange', { detail: { dark: dark } }));
  }

  function initReadingProgress() {
    var article = document.querySelector('.post-content');
    if (!article) {
      return;
    }

    var progressTrack = document.createElement('div');
    progressTrack.className = 'reading-progress';
    progressTrack.setAttribute('aria-hidden', 'true');

    var progressBar = document.createElement('div');
    progressBar.className = 'reading-progress__bar';
    progressTrack.appendChild(progressBar);
    document.body.appendChild(progressTrack);

    function updateReadingProgress() {
      // Distance the article's top has travelled above the viewport, over how
      // far it can travel. Articles shorter than the viewport snap to 0 or 1.
      var top = article.getBoundingClientRect().top;
      var scrollable = article.offsetHeight - window.innerHeight;
      var progress = scrollable > 0 ? -top / scrollable : (top <= 0 ? 1 : 0);

      progressBar.style.transform = 'scaleX(' + Math.min(1, Math.max(0, progress)) + ')';
    }

    window.addEventListener('scroll', updateReadingProgress, { passive: true });
    window.addEventListener('resize', updateReadingProgress, { passive: true });
    updateReadingProgress();
  }

  function initThemeToggle() {
    var btn = document.createElement('button');
    btn.className = 'global-theme-toggle';
    btn.id = 'global-theme-toggle';
    btn.type = 'button';
    btn.setAttribute('aria-label', 'Toggle dark mode');
    btn.innerHTML = '<span class="toggle-icon" id="global-toggle-icon"></span><span id="global-toggle-label"></span>';
    document.body.appendChild(btn);

    // head.html already resolved override, OS setting and time of day before
    // first paint; read that decision back instead of duplicating the rule here.
    applyTheme(root.classList.contains('dark'), false);

    // Follow the OS into dark mode while the page is open, unless the reader
    // has picked a theme themselves. Leaving OS dark hands back to the clock,
    // which only head.html knows, so that direction waits for the next load.
    if (window.matchMedia) {
      var osDark = window.matchMedia('(prefers-color-scheme: dark)');
      var onOsChange = function(event) {
        if (event.matches && !readThemeOverride()) {
          applyTheme(true, true);
        }
      };
      if (osDark.addEventListener) {
        osDark.addEventListener('change', onOsChange);
      }
    }

    btn.addEventListener('click', function() {
      var newDark = !root.classList.contains('dark');
      setThemeOverride(newDark ? 'dark' : 'light');
      applyTheme(newDark, true);
    });
  }

  function initHeadingAnchors() {
    document.querySelectorAll('.post-content :is(h2, h3, h4, h5, h6)[id]').forEach(function(heading) {
      if (heading.querySelector('.heading-anchor')) {
        return;
      }

      var headingText = heading.textContent ? heading.textContent.trim() : 'section';
      var anchor = document.createElement('a');
      anchor.className = 'heading-anchor';
      anchor.href = '#' + heading.id;
      anchor.setAttribute('aria-label', 'Link to ' + headingText);
      anchor.textContent = '#';
      heading.appendChild(anchor);
    });
  }

  function initThemeMedia() {
    function syncThemeMedia() {
      var dark = root.classList.contains('dark');

      document.querySelectorAll('img[data-light-src][data-dark-src]').forEach(function(image) {
        var nextSrc = dark ? image.dataset.darkSrc : image.dataset.lightSrc;
        if (image.getAttribute('src') !== nextSrc) {
          image.setAttribute('src', nextSrc);
        }
      });
    }

    syncThemeMedia();
    document.addEventListener('site:themechange', syncThemeMedia);
  }

  // Project tiles with a clip play it, and go back to the still afterwards: the
  // GIF under the pointer or keyboard focus, or a lighter copy as you scroll on
  // a touch screen. Nothing downloads until then.
  function initProjectClips() {
    if (!window.matchMedia) {
      return;
    }

    var canHover = window.matchMedia('(hover: hover) and (pointer: fine)');
    var calm = window.matchMedia('(prefers-reduced-motion: reduce)');

    var tiles = Array.from(document.querySelectorAll('.project-card__media img[data-gif]')).map(function(still) {
      var card = still.closest('.project-card');
      var link = card.querySelector('.project-card__link');
      var clip = null;

      function start(src) {
        if (calm.matches || clip) {
          return;
        }
        // A new image each time, so the clip starts from its first frame. The
        // still stays up until the whole clip is here.
        var next = clip = new Image();
        next.className = 'project-card__clip';
        next.alt = '';
        next.onload = function() {
          if (clip === next) {
            still.after(next);
          }
        };
        next.onerror = stop;
        next.src = src;
      }

      function stop() {
        if (clip) {
          clip.remove();
          clip = null;
        }
      }

      card.addEventListener('mouseenter', function() {
        if (canHover.matches) {
          start(still.dataset.gif);
        }
      });
      card.addEventListener('mouseleave', function() {
        if (canHover.matches) {
          stop();
        }
      });
      link.addEventListener('focus', function() {
        if (link.matches(':focus-visible')) {
          start(still.dataset.gif);
        }
      });
      link.addEventListener('blur', function() {
        if (canHover.matches) {
          stop();
        }
      });

      return {
        card: card,
        start: function() { start(still.dataset.touchClip || still.dataset.gif); },
        stop: stop
      };
    });

    if (tiles.length) {
      playOnScroll(tiles, canHover);
    }
  }

  // Without a pointer to hover, the row at the reading line plays. The line runs
  // from the top of the screen to the bottom as the page scrolls from start to
  // end, so every row gets its turn whatever the height of the screen.
  function playOnScroll(tiles, canHover) {
    var playing = [];
    var settle = 0;

    function rowAtLine() {
      var room = document.documentElement.scrollHeight - window.innerHeight;
      var line = window.innerHeight * (room > 0 ? Math.min(1, Math.max(0, window.scrollY / room)) : 0);
      var nearest = Infinity;
      var row = [];

      tiles.forEach(function(tile) {
        var box = tile.card.getBoundingClientRect();
        var away = Math.round(Math.max(box.top - line, line - box.bottom, 0));
        if (box.bottom <= 0 || box.top >= window.innerHeight || away > nearest) {
          return;
        }
        row = away < nearest ? [tile] : row.concat(tile);
        nearest = away;
      });
      return row;
    }

    function update() {
      var row = canHover.matches || document.hidden ? [] : rowAtLine();
      playing.forEach(function(tile) {
        if (row.indexOf(tile) < 0) {
          tile.stop();
        }
      });
      row.forEach(function(tile) { tile.start(); });
      playing = row;
    }

    // A moment's rest first, so a fast flick past a row doesn't download it.
    function queue() {
      clearTimeout(settle);
      settle = setTimeout(update, 120);
    }

    window.addEventListener('scroll', queue, { passive: true });
    window.addEventListener('resize', queue);
    document.addEventListener('visibilitychange', queue);
    queue();
  }

  function boot() {
    initReadingProgress();
    initThemeToggle();
    initHeadingAnchors();
    initThemeMedia();
    initProjectClips();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot);
  } else {
    boot();
  }
})();
