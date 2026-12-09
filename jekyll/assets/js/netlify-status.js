(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) {
    module.exports = api;
  } else {
    root.initNetlifyStatusBadge = api.initNetlifyStatusBadge;
    api.initNetlifyStatusBadge();
  }
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  const latestDeployUrl = 'https://api.netlify.com/api/v1/sites/93a34aa5-06c6-4fae-ab22-3b463c464ee6/deploys?production=true&per_page=1';
  const pollInterval = 15000;
  const activeBuildStates = new Set([
    'enqueued',
    'building',
    'processing',
    'preparing',
    'uploading'
  ]);

  function createNetlifyStatusController({
    document,
    window,
    fetch,
    badge,
    badgeImage,
  }) {
    let activeBuildId;
    let hideTimer;
    let pollTimer;
    let updateInProgress = false;

    const hideBadge = () => {
      window.clearTimeout(hideTimer);
      hideTimer = undefined;
      badge.hidden = true;
      badgeImage.removeAttribute('src');
    };

    const showBadge = (hideAfter) => {
      window.clearTimeout(hideTimer);
      hideTimer = undefined;

      badgeImage.onload = () => {
        badge.hidden = false;

        if (hideAfter) {
          hideTimer = window.setTimeout(hideBadge, hideAfter);
        }
      };
      badgeImage.onerror = hideBadge;
      badgeImage.src = `${badgeImage.dataset.src}?${Date.now()}`;
    };

    const update = async () => {
      if (document.visibilityState === 'hidden' || updateInProgress) return;
      updateInProgress = true;

      try {
        const response = await fetch(latestDeployUrl, { cache: 'no-store' });
        if (!response.ok) throw new Error(`Netlify returned ${response.status}`);

        const deployments = await response.json();
        const latestDeploy = Array.isArray(deployments) ? deployments[0] : undefined;

        if (activeBuildStates.has(latestDeploy?.state)) {
          activeBuildId = latestDeploy.id;
          showBadge();
        } else if (
          latestDeploy?.state === 'ready' &&
          latestDeploy.id === activeBuildId
        ) {
          activeBuildId = undefined;
          showBadge(3000);
        } else {
          if (
            latestDeploy?.state === 'error' &&
            latestDeploy.id === activeBuildId
          ) {
            activeBuildId = undefined;
          }
          hideBadge();
        }
      } catch (error) {
        hideBadge();
      } finally {
        updateInProgress = false;
      }
    };

    const stopPolling = () => {
      if (pollTimer !== undefined) {
        window.clearInterval(pollTimer);
        pollTimer = undefined;
      }
    };

    const startPolling = () => {
      stopPolling();
      if (document.visibilityState !== 'hidden') {
        pollTimer = window.setInterval(update, pollInterval);
      }
    };

    const handleVisibilityChange = () => {
      if (document.visibilityState === 'hidden') {
        stopPolling();
      } else {
        startPolling();
        update();
      }
    };

    return {
      update,
      startPolling,
      stopPolling,
      handleVisibilityChange,
    };
  }

  function initNetlifyStatusBadge() {
    const badge = document.getElementById('netlify-status-badge');
    const badgeImage = badge?.querySelector('img');
    if (!badge || !badgeImage) return;

    const controller = createNetlifyStatusController({
      document,
      window,
      fetch,
      badge,
      badgeImage,
    });

    document.addEventListener('visibilitychange', controller.handleVisibilityChange);

    if (document.visibilityState !== 'hidden') {
      controller.update();
      controller.startPolling();
    }

    return controller;
  }

  return {
    createNetlifyStatusController,
    initNetlifyStatusBadge,
  };
});
