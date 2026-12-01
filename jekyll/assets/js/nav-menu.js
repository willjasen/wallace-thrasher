document.addEventListener('DOMContentLoaded', function() {
  // Get the nav trigger checkbox
  const navTrigger = document.getElementById('nav-trigger');
  
  // If the screen is mobile-sized, ensure the menu starts collapsed
  function checkScreenSize() {
    if (window.innerWidth <= 600 && navTrigger) {
      navTrigger.checked = false;
    }
  }
  
  // Run on page load
  checkScreenSize();

  const navLabel = document.querySelector('label[for="nav-trigger"]');
  if (navLabel && navTrigger) {
    navLabel.addEventListener('keydown', function(event) {
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        navTrigger.checked = !navTrigger.checked;
      }
    });
  }
  
  // Also run when screen is resized
  window.addEventListener('resize', checkScreenSize);
  
  // Close menu when clicking outside
  document.addEventListener('click', function(event) {
    const siteNav = document.querySelector('.site-nav');
    
    // If we clicked outside the nav and the menu is open, close it
    if (siteNav && !siteNav.contains(event.target) && navTrigger && navTrigger.checked) {
      navTrigger.checked = false;
    }
  });
  
  // Handle dropdown toggle clicks
  const dropdownToggles = document.querySelectorAll('.dropdown-toggle');
  dropdownToggles.forEach(toggle => {
    toggle.addEventListener('click', function(event) {
      event.preventDefault();
      const dropdownItem = this.closest('.nav-dropdown');
      const willOpen = !dropdownItem.classList.contains('open');

      document.querySelectorAll('.nav-dropdown').forEach(item => {
        item.classList.remove('open');
        item.classList.remove('closing');
        const itemToggle = item.querySelector('.dropdown-toggle');
        if (itemToggle) itemToggle.setAttribute('aria-expanded', 'false');
      });

      if (willOpen) {
        dropdownItem.classList.add('open');
        this.setAttribute('aria-expanded', 'true');
      }
    });

    toggle.addEventListener('keydown', function(event) {
      if (event.key === 'Escape') {
        const dropdownItem = this.closest('.nav-dropdown');
        dropdownItem.classList.remove('open');
        dropdownItem.classList.remove('closing');
        this.setAttribute('aria-expanded', 'false');
        this.focus();
      }
    });
  });

  // Close dropdowns immediately when a submenu link is selected
  const dropdownLinks = document.querySelectorAll('.dropdown-menu .page-link');
  dropdownLinks.forEach(link => {
    link.addEventListener('click', function() {
      const dropdownItem = this.closest('.nav-dropdown');

      if (dropdownItem) {
        dropdownItem.classList.remove('open');
        dropdownItem.classList.add('closing');
        const toggle = dropdownItem.querySelector('.dropdown-toggle');
        if (toggle) toggle.setAttribute('aria-expanded', 'false');
      }

      if (navTrigger) {
        navTrigger.checked = false;
      }
    });
  });

  document.querySelectorAll('.nav-dropdown').forEach(dropdown => {
    dropdown.addEventListener('mouseleave', function() {
      this.classList.remove('closing');
    });
  });
  
  // Close dropdown when clicking outside on mobile
  document.addEventListener('click', function(event) {
    if (window.innerWidth <= 600) {
      const dropdowns = document.querySelectorAll('.nav-dropdown');
      dropdowns.forEach(dropdown => {
        if (!dropdown.contains(event.target) && dropdown.classList.contains('open')) {
          dropdown.classList.remove('open');
          const toggle = dropdown.querySelector('.dropdown-toggle');
          if (toggle) toggle.setAttribute('aria-expanded', 'false');
        }
      });
    }
  });
});
