// The steps of features/example.feature. cucumber-js is installed by mise, outside node_modules, so the steps are CommonJS: the
// test:bdd task points NODE_PATH at mise's copy, and `require` finds it there (an ES module import would not).
const assert = require("node:assert/strict");
const { Given, When, Then } = require("@cucumber/cucumber");

Given("the number {int}", function (n) {
  this.value = n;
});

When("I add {int}", function (n) {
  this.value += n;
});

Then("the result is {int}", function (n) {
  assert.equal(this.value, n);
});
